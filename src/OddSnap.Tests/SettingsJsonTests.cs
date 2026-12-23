using System.Collections;
using System.Reflection;
using System.Text.Json;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Settings saved by earlier versions, which worked out the format while running, must read and write the same.</summary>
public sealed class SettingsJsonTests
{
    private static readonly JsonSerializerOptions Earlier = new() { WriteIndented = true };

    [Fact]
    public void WritesDefaultsLikeEarlierVersions()
        => Assert.Equal(JsonSerializer.Serialize(new AppSettings(), Earlier), JsonSerializer.Serialize(new AppSettings(), SettingsJson.Default.Options));

    [Fact]
    public void EverySettingSurvives()
    {
        var settings = new AppSettings();
        int changed = Change(settings, 0);
        Assert.True(changed > 100, $"Only {changed} settings were changed.");

        string earlier = JsonSerializer.Serialize(settings, Earlier);
        Assert.NotEqual(JsonSerializer.Serialize(new AppSettings(), Earlier), earlier);
        Assert.Equal(earlier, JsonSerializer.Serialize(settings, SettingsJson.Default.Options));

        var read = JsonSerializer.Deserialize<AppSettings>(earlier, SettingsJson.Default.Options);
        Assert.Equal(JsonSerializer.Serialize(JsonSerializer.Deserialize<AppSettings>(earlier, Earlier), Earlier), JsonSerializer.Serialize(read, Earlier));
    }

    [Fact]
    public void MissingSettingsKeepTheirDefaults()
        => Assert.Equal(JsonSerializer.Serialize(JsonSerializer.Deserialize<AppSettings>("{}", Earlier), Earlier),
            JsonSerializer.Serialize(JsonSerializer.Deserialize<AppSettings>("{}", SettingsJson.Default.Options), Earlier));

    private static int Change(object target, int depth)
    {
        int changed = 0;
        foreach (var property in target.GetType().GetProperties(BindingFlags.Instance | BindingFlags.Public))
        {
            if (property.GetIndexParameters().Length > 0 || !property.CanRead)
                continue;

            var type = Nullable.GetUnderlyingType(property.PropertyType) ?? property.PropertyType;
            var value = property.GetValue(target);
            object? other = Other(type, value);
            if (other is not null && property.SetMethod is { IsPublic: true })
            {
                try { property.SetValue(target, other); changed++; }
                catch (TargetInvocationException) { }
            }
            else if (depth < 4 && type.Namespace?.StartsWith("OddSnap") == true && type.IsClass)
            {
                if (value is null && property.SetMethod is { IsPublic: true } && type.GetConstructor(Type.EmptyTypes) is not null)
                    property.SetValue(target, value = Activator.CreateInstance(type));
                if (value is not null)
                    changed += Change(value, depth + 1);
            }
            else if (type.IsGenericType && typeof(IEnumerable).IsAssignableFrom(type) && property.SetMethod is { IsPublic: true })
            {
                var arguments = type.GetGenericArguments();
                if (type.GetGenericTypeDefinition() == typeof(List<>) && Item(arguments[0], depth) is { } item)
                {
                    var list = (IList)Activator.CreateInstance(type)!;
                    list.Add(item);
                    property.SetValue(target, list);
                    changed++;
                }
                else if (type.GetGenericTypeDefinition() == typeof(Dictionary<,>) && Other(arguments[0], null) is { } key && Item(arguments[1], depth) is { } entry)
                {
                    var dictionary = (IDictionary)Activator.CreateInstance(type)!;
                    dictionary.Add(key, entry);
                    property.SetValue(target, dictionary);
                    changed++;
                }
                else
                    Assert.Fail($"{property.Name}: {type} is not covered by this test.");
            }
        }

        return changed;
    }

    private static object? Item(Type type, int depth)
    {
        if (Other(type, null) is { } simple)
            return simple;
        if (type.IsArray)
        {
            var array = Array.CreateInstance(type.GetElementType()!, 1);
            array.SetValue(Item(type.GetElementType()!, depth), 0);
            return array;
        }
        if (type.GetConstructor(Type.EmptyTypes) is null && !type.IsValueType)
            return null;
        var item = Activator.CreateInstance(type)!;
        Change(item, depth + 1);
        return item;
    }

    private static object? Other(Type type, object? value)
    {
        if (type == typeof(bool)) return value is not true;
        if (type == typeof(string)) return "changed <ü> & \"quoted\"";
        if (type.IsEnum) return Enum.GetValues(type).Cast<object>().Last(entry => !entry.Equals(value));
        if (type == typeof(int)) return value is int i ? i + 1 : 7;
        if (type == typeof(uint)) return value is uint u ? u + 1 : 7u;
        if (type == typeof(long)) return value is long l ? l + 1 : 7L;
        if (type == typeof(double)) return value is double d ? d + 0.5 : 0.5;
        if (type == typeof(float)) return value is float f ? f + 0.5f : 0.5f;
        if (type == typeof(DateTime)) return new DateTime(2026, 1, 2, 3, 4, 5, DateTimeKind.Utc);
        return null;
    }
}
