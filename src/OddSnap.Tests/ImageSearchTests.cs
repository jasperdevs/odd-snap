using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class ImageSearchTests
{
    private static readonly ImageSearchIndexService.KnownWord[] Words =
        new[] { "receipt", "recipe", "password", "error", "invoice", "2026", "look" }.Select(word => new ImageSearchIndexService.KnownWord(word, 5)).ToArray();

    [Theory]
    [InlineData("recipt", "receipt", 1)]
    [InlineData("pasword", "password", 1)]
    [InlineData("reciept", "receipt", 1)] // swapped letters are one typo
    [InlineData("invoice", "invoice", 0)]
    [InlineData("cat", "horse", 3)]
    public void CountsTypos(string typed, string meant, int expected)
        => Assert.Equal(expected, ImageSearchIndexService.TypoDistance(typed, meant, 2));

    [Theory]
    [InlineData(125)]
    [InlineData(126)]
    public void AdjacentSwapWorksAcrossTheStackBufferLimit(int length)
    {
        var prefix = new string('x', length);
        Assert.Equal(1, ImageSearchIndexService.TypoDistance(prefix + "ab", prefix + "ba", 2));
    }

    [Fact]
    public void MisspelledWordAlsoSearchesTheClosestKnownWords()
    {
        var query = ImageSearchIndexService.BuildFtsQuery("pasword invoice", ImageSearchSourceOptions.All, exactMatch: false, Words);

        Assert.Contains("\"password\"*", query);
        Assert.DoesNotContain("OR \"invoice\"", query);
        Assert.Contains(" AND ", query);
    }

    [Theory]
    [InlineData("invo")] // the start of a known word
    [InlineData("2025")] // numbers are never guessed
    [InlineData("eror", true)]
    public void OnlyGuessesWhenNothingMatches(string typed, bool exact = false)
        => Assert.DoesNotContain(" OR ", ImageSearchIndexService.BuildFtsQuery(typed, ImageSearchSourceOptions.All, exact, Words));

    [Theory]
    [InlineData("learn", "leam")]
    [InlineData("email", "emai1")]
    [InlineData("network", "netvvork")]
    [InlineData("2026", "2e26")]
    [InlineData("video37", "vide037")]
    public void FindsWordsThatWereMisread(string typed, string read)
        => Assert.Contains($"\"{read}\"*", Query(typed, (typed, 9), (read, 1)));

    [Theory]
    [InlineData("100", "look")]
    [InlineData("look", "1001")]
    [InlineData("2026", "2025")]
    [InlineData("feel", "fool")]
    public void OtherWordsAreNotTakenForMisreadOnes(string typed, string other)
        => Assert.DoesNotContain(other, Query(typed, (typed, 9), (other, 9)));

    [Fact]
    public void ATypoIsForgiven_WhileTypingAndWhenAPictureHasTheSameTypo()
    {
        Assert.Contains("\"receipt\"*", Query("recie", ("receipt", 9)));
        Assert.Contains("\"receipt\"*", Query("reciept", ("receipt", 9), ("reciept", 1)));
        Assert.DoesNotContain("from", Query("form", ("form", 9), ("from", 9)));
    }

    private static string Query(string typed, params (string Text, int Pictures)[] known) =>
        ImageSearchIndexService.BuildFtsQuery(typed, ImageSearchSourceOptions.All, exactMatch: false,
            known.Select(word => new ImageSearchIndexService.KnownWord(word.Text, word.Pictures)).ToArray());

    [Fact]
    public void OnlySearchesTheChosenSources()
        => Assert.StartsWith("{fileName} :", ImageSearchIndexService.BuildFtsQuery("invoice", ImageSearchSourceOptions.FileName, exactMatch: false, Words));

    [Fact]
    public void AfterACaptureOnlyNewAndRecentPicturesAreLookedAt()
    {
        var images = Enumerable.Range(0, 3000).Select(i => new HistoryEntry { FilePath = $@"C:\shots\{i}.png" }).ToList();
        var records = images.ToDictionary(e => e.FilePath, e => Record(e.FilePath), StringComparer.OrdinalIgnoreCase);

        // Edited pictures move to the front, so the first ones are checked although they are in the index.
        Assert.Equal(images.Take(32), Select());

        records.Remove(images[2000].FilePath); // never read
        records[images[2001].FilePath].OcrCompleted = false; // could not be read
        records[images[2002].FilePath].OcrEngineId = "older";
        records[images[2003].FilePath].OcrLanguageTag = "de";
        Assert.Equal(images.Take(32).Concat(images.Skip(2000).Take(4)), Select());

        // One that failed is read again when it is time, and not after the last try.
        var failed = records[images[2500].FilePath];
        (failed.OcrCompleted, failed.OcrState, failed.OcrRetryCount, failed.NextOcrRetryUtcTicks) = (false, ImageSearchOcrState.RetryableError, 1, DateTime.UtcNow.AddMinutes(5).Ticks);
        Assert.DoesNotContain(images[2500], Select());
        failed.NextOcrRetryUtcTicks = DateTime.UtcNow.AddMinutes(-1).Ticks;
        Assert.Contains(images[2500], Select());
        failed.OcrState = ImageSearchOcrState.Failed;
        Assert.DoesNotContain(images[2500], Select());

        List<HistoryEntry> Select() => ImageSearchIndexService.SelectChanged(images, records, "en-US", "engine");
        static ImageSearchIndexRecord Record(string path) =>
            new() { FilePath = path, OcrCompleted = true, OcrState = ImageSearchOcrState.Indexed, OcrLanguageTag = "en-US", OcrEngineId = "engine" };
    }

    [Fact]
    public void WordsNextToEachOtherAreLookedUpInTheIndex()
    {
        // The last word may still be unfinished while typing, but not when the match has to be exact.
        Assert.Equal("{ocrText} : \"unpaid invo\"*", ImageSearchIndexService.BuildPhraseQuery("unpaid invo", exactMatch: false));
        Assert.Equal("{ocrText} : \"unpaid invoice\"", ImageSearchIndexService.BuildPhraseQuery("unpaid invoice", exactMatch: true));
    }
}
