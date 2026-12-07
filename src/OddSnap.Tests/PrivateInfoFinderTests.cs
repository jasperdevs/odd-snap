using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class PrivateInfoFinderTests
{
    private static string[] Found(string text) => PrivateInfoFinder.Find(text).Select(range => text[range.From..range.To]).Distinct().ToArray();

    [Theory]
    [InlineData("Mail jane.doe+home@example.co.uk today", "jane.doe+home@example.co.uk")]
    [InlineData("jane.doe @ example.com", "jane.doe @ example.com")] // recognition adds spaces
    [InlineData("Call +44 20 7946 0958 now", "+44 20 7946 0958")]
    [InlineData("(212) 555-0134", "(212) 555-0134")]
    [InlineData("212-555-0134 or later", "212-555-0134")]
    [InlineData("06 12 34 56 78", "06 12 34 56 78")]
    [InlineData("Phone: 555-0134", "555-0134")]
    [InlineData("Card 4242 4242 4242 4242 exp", "4242 4242 4242 4242")]
    [InlineData("SSN 078-05-1120", "078-05-1120")]
    [InlineData("IBAN DE89 3704 0044 0532 0130 00", "DE89 3704 0044 0532 0130 00")]
    [InlineData("Password: hunter2!", "hunter2!")]
    [InlineData("key sk-demo-9fK2mQx71LpZ", "sk-demo-9fK2mQx71LpZ")]
    [InlineData("ghp_16C7e42F292c6912E7710c838347Ae178B4a", "ghp_16C7e42F292c6912E7710c838347Ae178B4a")]
    [InlineData("aws AKIAIOSFODNN7EXAMPLE", "AKIAIOSFODNN7EXAMPLE")]
    [InlineData("session x7Kp2QmZ91vTb4LrWs8NcY3d ok", "x7Kp2QmZ91vTb4LrWs8NcY3d")]
    [InlineData("from 203.0.113.42 today", "203.0.113.42")]
    public void FindsPrivateInfo(string text, string expected) => Assert.Contains(expected, Found(text));

    [Theory]
    [InlineData("Updated 2026-12-06 21:13:05")]
    [InlineData("On 06.12.2026 at 9:00")]
    [InlineData("12/6/2026 8:12 PM")]
    [InlineData("Total: 1,299.00 of 12,500.50")]
    [InlineData("1920 x 1080, 60 fps, 48000 Hz")]
    [InlineData("Order 1234567890123456")] // fails the card check
    [InlineData("Windows 10.0.26300.1 build")]
    [InlineData("Router at 192.168.1.1 or 127.0.0.1")]
    [InlineData("Version 4.19.0.2")]
    [InlineData("commit 9175a5d8f3b2c1e0a4d7f6b5c8e9a0d1f2b3c4d5")]
    [InlineData("C:\\Users\\Sam\\Pictures\\Screenshot2026December06Final.png")]
    [InlineData("https://example.com/articles/How-To-Grow-Tomatoes-2026")]
    [InlineData("InternationalizationConfigurationService")]
    [InlineData("the token was lost and the pin fell down")]
    [InlineData("Save 20% on 3 items, 4.5 stars")]
    [InlineData("10 20 30 40 50 60")]
    public void LeavesEverythingElse(string text) => Assert.Empty(Found(text));
}
