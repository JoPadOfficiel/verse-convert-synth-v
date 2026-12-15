//! One admission gate for public v1 reads. Status checks never spend a read slot.
use super::{Duration, Failure, Instant};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default)]
pub(super) struct Traffic {
    last_start: Option<Instant>,
    limited: Option<(Instant, Option<u64>)>,
    queue: VecDeque<u64>,
    next_ticket: u64,
    active: bool,
}

pub(super) type Gate = Arc<Mutex<Traffic>>;

pub(super) fn production_gate() -> Gate {
    static SHARED: OnceLock<Gate> = OnceLock::new();
    SHARED.get_or_init(Gate::default).clone()
}

// Local pacing, not a claim about a provider rate. A missing Retry-After
// gives us no server deadline, so apply a conservative local pause.
const SPACING: Duration = Duration::from_millis(350);
const LOCAL_PAUSE: u64 = 60;
pub(super) const MAX_WAIT: Duration = Duration::from_secs(20 * 60);

impl Traffic {
    pub(super) fn limit(&mut self, now: Instant, seconds: Option<u64>) {
        self.limited = Some((now, seconds));
    }

    fn expire_limit(&mut self, now: Instant) {
        if self.limited.is_some_and(|(at, seconds)| {
            now.saturating_duration_since(at) >= Duration::from_secs(seconds.unwrap_or(LOCAL_PAUSE))
        }) {
            self.limited = None;
        }
    }

    fn delay(&self, now: Instant) -> Duration {
        if let Some((at, seconds)) = self.limited {
            let cooldown = Duration::from_secs(seconds.unwrap_or(LOCAL_PAUSE));
            let wait = cooldown.saturating_sub(now.saturating_duration_since(at));
            if !wait.is_zero() {
                return wait;
            }
        }
        self.last_start.map_or(Duration::ZERO, |at| {
            SPACING.saturating_sub(now.saturating_duration_since(at))
        })
    }
}

/// Owns the sole in-flight slot, including response body consumption.
pub(super) struct Permit(Gate);
impl Permit {
    pub(super) fn limit(&self, now: Instant, seconds: Option<u64>) {
        if let Ok(mut state) = self.0.lock() {
            state.limit(now, seconds);
        }
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0.lock() {
            state.active = false;
        }
    }
}

struct Ticket {
    gate: Gate,
    id: u64,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        if let Ok(mut state) = self.gate.lock() {
            state.queue.retain(|id| *id != self.id);
        }
    }
}

// Waiting is charged to the caller's deadline. A cancelled waiter leaves the
// queue immediately; later callers cannot pass an earlier live ticket.
pub(super) fn admit(gate: &Gate, timeout: Duration) -> Result<(Permit, Duration), Failure> {
    let start = Instant::now();
    let ticket = {
        let mut state = gate.lock().map_err(|_| Failure::Unavailable)?;
        let id = state.next_ticket;
        state.next_ticket = id.checked_add(1).ok_or(Failure::Unavailable)?;
        state.queue.push_back(id);
        Ticket {
            gate: gate.clone(),
            id,
        }
    };
    loop {
        crate::pronunciation::check_work().map_err(|_| Failure::Unavailable)?;
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(Failure::Timeout);
        }
        let delay = {
            let mut state = gate.lock().map_err(|_| Failure::Unavailable)?;
            let now = Instant::now();
            state.expire_limit(now);
            let wait = state.delay(now);
            if state.queue.front() == Some(&ticket.id) && !state.active {
                if wait >= remaining || remaining.saturating_sub(wait) < Duration::from_millis(200)
                {
                    if let Some((at, seconds)) = state.limited {
                        if wait >= remaining {
                            let elapsed = now.saturating_duration_since(at).as_secs();
                            return Err(Failure::http(
                                429,
                                seconds.map(|s| s.saturating_sub(elapsed)),
                            ));
                        }
                    }
                    return Err(Failure::BUDGET_EXHAUSTED);
                }
                if wait.is_zero() {
                    state.queue.pop_front();
                    state.active = true;
                    state.last_start = Some(now);
                    drop(state);
                    return Ok((Permit(gate.clone()), remaining));
                }
                wait
            } else {
                Duration::from_millis(10)
            }
        };
        std::thread::sleep(delay.min(remaining).min(Duration::from_millis(25)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_once_after_server_cooldown() {
        for second_limited in [false, true] {
            check_retry(second_limited);
        }
    }

    fn check_retry(second_limited: bool) {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            for attempt in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            length = value.trim().parse::<usize>().unwrap();
                        }
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let reply = if attempt == 0 || second_limited {
                    "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                };
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        let mut client = super::super::Client::loopback(&origin);
        client.traffic = Some(Gate::default());
        let result = client.post_read("hello", "en", Some(Duration::from_secs(3)));
        if second_limited {
            assert_eq!(result, Err(Failure::http(429, Some(0))));
        } else {
            assert_eq!(result.unwrap(), b"{}");
        }
        worker.join().unwrap();
    }

    #[test]
    fn expired_cooldown_does_not_classify_spacing_as_429() {
        let now = Instant::now();
        let mut state = Traffic {
            last_start: Some(now),
            ..Default::default()
        };
        state.limit(now - Duration::from_secs(60), None);
        state.expire_limit(now);
        assert!(state.limited.is_none());
        assert_eq!(state.delay(now), SPACING);
    }

    #[test]
    fn long_retry_after_does_not_exceed_deadline() {
        let gate = Gate::default();
        gate.lock().unwrap().limit(Instant::now(), Some(u64::MAX));
        assert!(matches!(
            admit(&gate, Duration::from_secs(1)),
            Err(Failure {
                http_status: Some(429),
                ..
            })
        ));
        assert!(gate.lock().unwrap().queue.is_empty());
    }

    #[test]
    fn timed_out_waiter_leaves_fifo() {
        let gate = Gate::default();
        let (held, _) = admit(&gate, Duration::from_secs(2)).unwrap();
        assert!(admit(&gate, Duration::from_millis(30)).is_err());
        assert!(gate.lock().unwrap().queue.is_empty());
        drop(held);
        assert!(admit(&gate, Duration::from_secs(2)).is_ok());
    }

    #[test]
    fn queued_callers_get_the_slot_in_order() {
        use std::{sync::mpsc, thread};
        let gate = Gate::default();
        let (held, _) = admit(&gate, Duration::from_secs(3)).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut workers = Vec::new();
        for id in 0..2 {
            let worker_gate = gate.clone();
            let tx = tx.clone();
            workers.push(thread::spawn(move || {
                let (_permit, _) = admit(&worker_gate, Duration::from_secs(3)).unwrap();
                tx.send(id).unwrap();
            }));
            let start = Instant::now();
            while gate.lock().unwrap().queue.len() != id + 1 {
                assert!(start.elapsed() < Duration::from_secs(2));
                thread::sleep(Duration::from_millis(5));
            }
        }
        drop(held);
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), 0);
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), 1);
        for worker in workers {
            worker.join().unwrap();
        }
    }

    #[test]
    fn spacing_and_cooldown_do_not_invent_retry_headers() {
        let now = Instant::now();
        let mut traffic = Traffic {
            last_start: Some(now),
            ..Default::default()
        };
        assert_eq!(traffic.delay(now), SPACING);
        traffic.limit(now, None);
        assert_eq!(
            traffic.delay(now + Duration::from_secs(59)),
            Duration::from_secs(1)
        );
        assert_eq!(traffic.delay(now + Duration::from_secs(60)), Duration::ZERO);
        traffic.limit(now, Some(120));
        assert_eq!(
            traffic.delay(now + Duration::from_secs(30)),
            Duration::from_secs(90)
        );
        assert_eq!(
            traffic.delay(now + Duration::from_secs(120)),
            Duration::ZERO
        );
        traffic.limit(now, Some(u64::MAX));
        assert_eq!(traffic.delay(now), Duration::from_secs(u64::MAX));
    }
}
