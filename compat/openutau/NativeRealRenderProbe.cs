using System;
using System.Collections.Concurrent;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;
using NAudio.Wave;
using OpenUtau.Classic;
using OpenUtau.Core;
using OpenUtau.Core.DiffSinger;
using OpenUtau.Core.Format;
using OpenUtau.Core.Render;
using OpenUtau.Core.Ustx;
using OpenUtau.Core.Util;
using Xunit;

namespace OpenUtau.App {
    public class VerseRealRenderProbe {
        [Fact]
        public void RenderSyntheticVerseExportsWithInstalledBank() {
            System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
            string fixtures = Environment.GetEnvironmentVariable("VERSE_RENDER_FIXTURES")!;
            string bankDir = Environment.GetEnvironmentVariable("VERSE_RENDER_BANK")!;
            string output = Environment.GetEnvironmentVariable("VERSE_RENDER_OUTPUT")!;
            using var evidence = JsonDocument.Parse(File.ReadAllText(
                Environment.GetEnvironmentVariable("VERSE_RENDER_PROBE")!));
            var local = new System.Collections.Generic.Dictionary<string, string> {
                ["es-jodio"] = "jodí'o", ["pt-brigado"] = "brigado", ["pt-tendeu"] = "tendeu",
                ["de-ich"] = "ich's", ["de-wenn"] = "wenn's", ["de-mach"] = "mach's",
                ["de-ne"] = "'ne", ["de-nen"] = "'nen",
            };
            var queue = new ConcurrentQueue<Action>();
            DocManager.Inst.PostOnUIThread = action => queue.Enqueue(action);
            DocManager.Inst.Initialize(Thread.CurrentThread, TaskScheduler.Default);
            var voicebank = new Voicebank { File = Path.Combine(bankDir, "character.txt"), BasePath = bankDir };
            VoicebankLoader.LoadVoicebank(voicebank);
            var singer = new DiffSingerSinger(voicebank);
            Assert.Empty(singer.Errors);
            foreach (string lang in new[] {"fr","en","es","pt","de", "es-jodio", "pt-brigado", "pt-tendeu", "de-ich", "de-wenn", "de-mach", "de-ne", "de-nen"}) {
                var project = Yaml.DefaultDeserializer.Deserialize<UProject>(File.ReadAllText(Path.Combine(fixtures, lang + ".ustx")));
                Ustx.AddDefaultExpressions(project);
                project.AfterLoad();
                foreach (var track in project.tracks) {
                    track.Singer = singer;
                    track.RendererSettings = new URenderSettings { renderer = Renderers.DIFFSINGER };
                }
                DocManager.Inst.ExecuteCmd(new LoadProjectNotification(project));
                project.ValidateFull();
                var part = (UVoicePart)project.parts.Single();
                var deadline = DateTime.UtcNow.AddSeconds(90);
                while (part.phonemes.Count == 0 && DateTime.UtcNow < deadline) {
                    while (queue.TryDequeue(out var a)) a();
                    Thread.Sleep(20);
                }
                while (queue.TryDequeue(out var a)) a();
                Assert.NotEmpty(part.phonemes);
                Assert.All(part.phonemes, ph => Assert.False(ph.Error));
                var actualPhones = part.phonemes.Select(ph => ph.phoneme).ToArray();
                if (local.TryGetValue(lang, out var word)) {
                    var observed = evidence.RootElement.GetProperty(word).GetProperty("observed").GetString()!;
                    Assert.Equal(observed.Split(' '), actualPhones);
                }
                var expected = lang switch {
                    "fr" => new[] {"sh", "p", "ee"},
                    "en" => new[] {"g", "ow", "ah", "n"},
                    "es" => new[] {"p", "a", "l"},
                    "pt" => new[] {"d", "o", "s", "e"},
                    "es-jodio" => new[] {"x", "o", "D", "i", "o"},
                    "pt-brigado" => new[] {"b", "r", "i", "g", "a", "d", "u"},
                    "pt-tendeu" => new[] {"t", "en", "d", "e", "w"},
                    "de-ich" => new[] {"q", "i", "ch", "s"},
                    "de-wenn" => new[] {"v", "e", "n", "s"},
                    "de-mach" => new[] {"m", "a", "xh", "s"},
                    "de-ne" => new[] {"n", "e"},
                    "de-nen" => new[] {"n", "e", "n"},
                    _ => new[] {"g", "eh", "ts"},
                };
                var stripped = actualPhones.Select(p => p.Contains("/") ? p.Split('/').Last() : p).ToArray();
                Assert.Equal(expected, stripped);
                File.WriteAllText(Path.Combine(output, lang + ".phones.txt"), string.Join(" ", actualPhones));

                var phrases = RenderPhrase.FromPart(project, project.tracks[0], part);
                Assert.NotEmpty(phrases);
                using var cancellation = new CancellationTokenSource(TimeSpan.FromMinutes(3));
                using var wav = new WaveFileWriter(Path.Combine(output, lang + ".wav"), new WaveFormat(44100, 16, 1));
                double energy = 0;
                long sampleCount = 0;
                foreach (var phrase in phrases) {
                    var result = new DiffSingerRenderer().Render(phrase, new Progress(1), 0, cancellation, false).GetAwaiter().GetResult();
                    Assert.NotNull(result.samples);
                    Assert.NotEmpty(result.samples);
                    foreach (float sample in result.samples) {
                        Assert.True(float.IsFinite(sample));
                        energy += sample * sample;
                        sampleCount++;
                        wav.WriteSample(sample);
                    }
                }
                Assert.True(energy > 0);
                File.WriteAllText(Path.Combine(output, lang + ".metrics.txt"),
                    $"samples={sampleCount}\nenergy={energy.ToString("R", System.Globalization.CultureInfo.InvariantCulture)}\n");
                Console.WriteLine($"Verse native render {lang} energy={energy:R} phones={part.phonemes.Count}");
            }
        }
    }
}
