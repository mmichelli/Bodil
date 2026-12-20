using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Ekorn;

/// The vouchers, the review and the log.
public sealed partial class MainWindow
{
    private string? copiedNote;   // «Kopiert til utklippstavla», under the button just pressed

    private UIElement Bilag()
    {
        var b = Side;
        var page = Ui.Stack(16);
        page.Children.Add(Ui.H1(b.S("tittel")));
        page.Children.Add(Ui.Text(b.S("undertittel"), "EkornDim"));
        page.Children.Add(Ui.Small(b.S("om")));
        if (Ui.Note(b?["kvittering"]) is { } k) page.Children.Add(k);

        var tv = b?["til_veiviseren"];
        var finn = b?["finn"];
        page.Children.Add(Ui.Buttons(
            Ui.Button(tv.S("knapp"), () => Show("veiviser", Year), help: tv.S("hjelp")),
            Ui.Button(finn.S("knapp"), async () => { if (await PickFolder() is { } p) Run("finn_bilag", Args(("aar", Year), ("path", p))); }, help: finn.S("hjelp"))));

        if (b.Maybe("feil") is { } fault) { page.Children.Add(Ui.Bar(fault, InfoBarSeverity.Error)); return page; }
        if (b.Maybe("ingen") is { } none) page.Children.Add(Ui.Para(none, "EkornDim"));
        if (b?["status"] is { } st) page.Children.Add(Ui.Bar(st.S("tekst"), st.B("alt_er_der") ? InfoBarSeverity.Success : InfoBarSeverity.Warning));

        foreach (var r in b.A("bilag"))
        {
            var nr = r.S("nr");
            var head = new Grid { ColumnSpacing = 12 };
            head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            head.ColumnDefinitions.Add(new ColumnDefinition());
            head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var sign = new Grid { Width = 20, Height = 20, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 2, 0, 0) };
            sign.Children.Add(Ui.Dot(r.B("lagt_ved") ? "success" : "dim", 18));
            if (r.B("lagt_ved"))
            {
                var tick = Ui.Icon("\uE73E", 10);
                tick.Foreground = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.White);
                tick.HorizontalAlignment = HorizontalAlignment.Center; tick.VerticalAlignment = VerticalAlignment.Center;
                sign.Children.Add(tick);
            }
            head.Children.Add(sign);
            var name = Ui.Text(r.S("gjelder"), null, Ui.Base);
            name.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
            Grid.SetColumn(name, 1); head.Children.Add(name);
            var badge = Ui.Badge(r.S("merke"), r.B("mangler") ? "warning" : "dim");
            badge.VerticalAlignment = VerticalAlignment.Top;
            Grid.SetColumn(badge, 2); head.Children.Add(badge);

            var card = Ui.Stack(6, head, Ui.Para(r.S("dokument")), Ui.Small(r.S("hvorfor")));
            foreach (var f in r.Strings("filer")) card.Children.Add(Ui.Small(f, "EkornSuccess"));
            if (r.Maybe("feil") is { } e) card.Children.Add(Ui.Small(e, "EkornError"));
            card.Children.Add(Gap(Ui.Button(r.S("knapp"), async () => { if (await PickFile() is { } p) Run("legg_ved", Args(("aar", Year), ("nr", nr), ("path", p))); }), 6));
            page.Children.Add(Ui.Card(card, 18));
        }
        return page;
    }

    /// What `finn_bilag` found in a folder: a suggestion for each file, nothing attached yet.
    private async Task ShowFound(JsonNode? r)
    {
        if (r is null) return;
        var year = r.I("aar");
        var list = Ui.Stack(12, Ui.Para(r.S("innledning")));
        ContentDialog? dialog = null;
        foreach (var f in r.A("filer"))
        {
            var name = Ui.Text(f.S("navn"), null, Ui.Base);
            name.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
            var card = Ui.Stack(6, name);
            if (f.Maybe("merknad") is { } m) card.Children.Add(Ui.Small(m));
            var path = f.S("path");
            var buttons = f.A("forslag").Select(s =>
            {
                var nr = s.S("nr");
                return (UIElement)Ui.Button(s.S("knapp"), () => { Run("legg_ved", Args(("aar", year), ("nr", nr), ("path", path))); dialog?.Hide(); }, accent: s.B("framhevet"));
            }).ToArray();
            if (buttons.Length > 0) card.Children.Add(Ui.Buttons(buttons));
            list.Children.Add(Ui.Card(card, 14));
        }
        dialog = NewDialog(r.S("tittel"), new ScrollViewer { Content = list, MaxHeight = 520 }, close: Text("felles.avbryt"));
        await ShowAsync(dialog);
    }

    /// The review and the log: a document from the core, to read, copy and save.
    private UIElement Document()
    {
        var d = Side;
        var page = Ui.Stack(16);
        page.Children.Add(Ui.H1(d.S("tittel")));
        page.Children.Add(Ui.Para(d.S("undertittel"), "EkornDim"));
        if (Ui.Note(d?["kvittering"]) is { } k) page.Children.Add(k);
        if (d.Maybe("feil") is { } fault) { page.Children.Add(Ui.Bar(fault, InfoBarSeverity.Error)); return page; }
        if (d.Maybe("funn") is { } found) page.Children.Add(Ui.Bar(found, InfoBarSeverity.Error));

        var text = d.S("tekst");
        var copyHelp = Text(Screen == "logg" ? "logg.kopier.hjelp" : "gjennomgang.kopier.hjelp");
        var buttons = new List<UIElement> { Ui.Button(Text("felles.kopier"), () => { Copy(text); copiedNote = Screen; local++; Render(); }, help: copyHelp) };
        if (d?["lagre"] is { } save)
        {
            var name = save.S("filnavn");
            buttons.Add(Ui.Button(save.S("knapp"), async () => { if (await PickSave(name, "Markdown") is { } p) Run("gjennomgang_lagre", Args(("aar", Year), ("path", p))); }, accent: true, help: save.S("hjelp")));
        }
        page.Children.Add(Ui.Buttons(buttons.ToArray()));
        if (copiedNote == Screen) { page.Children.Add(Ui.Small(Text("felles.kopiert"), "EkornSuccess")); copiedNote = null; }

        page.Children.Add(Ui.Card(Ui.Document(d?["linjer"]), 24));
        return page;
    }
}
