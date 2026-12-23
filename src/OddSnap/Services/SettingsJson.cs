using System.Text.Json.Serialization;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>
/// How settings are read and written, worked out when OddSnap is built. Worked out at every start instead, it took
/// thousands of small pieces of code, and a quarter of a second.
/// </summary>
[JsonSourceGenerationOptions(WriteIndented = true)]
[JsonSerializable(typeof(AppSettings))]
internal sealed partial class SettingsJson : JsonSerializerContext;
