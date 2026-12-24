using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Xml;
using System.Xml.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Text;

namespace OddSnap.Generator;

[Generator]
public sealed class XamlGenerator : IIncrementalGenerator
{
    private const string Xaml = "http://schemas.microsoft.com/winfx/2006/xaml", Presentation = "http://schemas.microsoft.com/winfx/2006/xaml/presentation", Ui = "http://schemas.lepo.co/wpfui/2022/xaml";

    /// <summary>The same places that XamlReader looks for a type.</summary>
    private static readonly string[] PresentationNamespaces =
    {
        "System.Windows", "System.Windows.Controls", "System.Windows.Controls.Primitives", "System.Windows.Media", "System.Windows.Shapes", "System.Windows.Documents", "System.Windows.Data"
    };

    private static readonly DiagnosticDescriptor Broken = new("ODD001", "XAML", "{0}", "XAML", DiagnosticSeverity.Error, true);

    private sealed class Page
    {
        public string Path = "", Class = "";
        public List<(string Name, string Space, string Type)> Named = new();
        public string? Error;
    }

    public void Initialize(IncrementalGeneratorInitializationContext context)
    {
        var pages = context.AdditionalTextsProvider.Where(file => file.Path.EndsWith(".xaml", StringComparison.OrdinalIgnoreCase)).Select(Read).Where(page => page is not null).Collect();
        context.RegisterSourceOutput(pages.Combine(context.CompilationProvider), (output, both) => Write(output, both.Left!, both.Right));
    }

    private static Page? Read(AdditionalText file, CancellationToken stop)
    {
        var page = new Page { Path = Path.GetFileName(file.Path) };
        try
        {
            var root = XElement.Parse(file.GetText(stop)?.ToString() ?? "");
            if (root.Attribute(XName.Get("Class", Xaml)) is not { } owner)
                return null;
            page.Class = owner.Value;
            Collect(root, page);
        }
        catch (XmlException problem)
        {
            page.Error = page.Path + ": " + problem.Message;
        }

        return page;
    }

    private static void Collect(XElement element, Page page)
    {
        // What is in a template is made anew for each use, so it has no field.
        if (element.Name.LocalName.EndsWith("Template", StringComparison.Ordinal) && element.Name.LocalName.IndexOf('.') < 0)
            return;
        if ((element.Attribute(XName.Get("Name", Xaml)) ?? element.Attribute("Name")) is { } name)
            page.Named.Add((name.Value, element.Name.NamespaceName, element.Name.LocalName));
        foreach (var child in element.Elements())
            Collect(child, page);
    }

    private static string? FindType(Compilation compilation, string space, string name)
    {
        IEnumerable<string> places = space switch
        {
            Presentation => PresentationNamespaces.Select(prefix => prefix + "." + name),
            Ui => new[] { "Wpf.Ui.Controls." + name },
            _ when space.StartsWith("clr-namespace:", StringComparison.Ordinal) => new[] { space.Substring("clr-namespace:".Length).Split(';')[0] + "." + name },
            _ => Array.Empty<string>()
        };
        return places.FirstOrDefault(place => compilation.GetTypeByMetadataName(place) is not null);
    }

    private static void Write(SourceProductionContext output, ImmutableArray<Page?> pages, Compilation compilation)
    {
        foreach (var page in pages)
        {
            if (page!.Error is { } error)
            {
                output.ReportDiagnostic(Diagnostic.Create(Broken, Location.None, error));
                continue;
            }

            int dot = page.Class.LastIndexOf('.');
            var fields = new StringBuilder();
            var cases = new StringBuilder();
            foreach (var (name, space, type) in page.Named)
            {
                if (FindType(compilation, space, type) is not { } full)
                {
                    output.ReportDiagnostic(Diagnostic.Create(Broken, Location.None, $"{page.Path}: there is no type '{type}' for '{name}'"));
                    continue;
                }

                fields.Append("    internal global::").Append(full).Append(' ').Append(name).AppendLine(" = null!;");
                cases.Append("                case \"").Append(name).Append("\": ").Append(name).Append(" = (global::").Append(full).AppendLine(")item; break;");
            }

            output.AddSource(page.Path + ".g.cs", SourceText.From($$"""
                // Made from {{page.Path}}.
                #nullable enable
                #pragma warning disable CS1522 // nothing in it has a name
                namespace {{page.Class.Substring(0, dot)}};

                partial class {{page.Class.Substring(dot + 1)}}
                {
                {{fields}}
                    private bool _contentLoaded;

                    public void InitializeComponent()
                    {
                        if (_contentLoaded)
                            return;
                        _contentLoaded = true;
                        global::System.Windows.Markup.XamlReader.LoadInto(this, "Xaml/{{page.Path}}", (name, item) =>
                        {
                            switch (name)
                            {
                {{cases}}
                            }
                        });
                    }
                }

                """, Encoding.UTF8));
        }
    }
}
