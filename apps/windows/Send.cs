using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Ekorn;

/// «Send inn»: Maskinporten, and the three documents, each sent only when the owner types the
/// confirmation in the dialog.
public sealed partial class MainWindow
{
    private string clientId = "", kid = "";

    private UIElement SendPage()
    {
        var s = Side;
        var page = Ui.Stack(16);
        page.Children.Add(Ui.H1(s.S("tittel")));
        page.Children.Add(Ui.Para(s.S("undertittel"), "EkornDim"));

        var summary = Ui.Stack(8);
        foreach (var o in s.A("oversikt"))
        {
            var g = new Grid { ColumnSpacing = 16 };
            g.ColumnDefinitions.Add(new ColumnDefinition());
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            g.Children.Add(Ui.Text(o.S("status")));
            var to = Ui.Small(o.S("til"));
            Grid.SetColumn(to, 1); g.Children.Add(to);
            summary.Children.Add(g);
        }
        if (summary.Children.Count > 0) page.Children.Add(Ui.Card(summary, 16));

        if (s?["miljo"] is { } env) page.Children.Add(Ui.Bar(env.S("tekst"), env.B("advarsel") ? InfoBarSeverity.Warning : InfoBarSeverity.Informational));
        if (s.Maybe("annet_sted") is { } elsewhere) page.Children.Add(Ui.Bar(elsewhere, InfoBarSeverity.Error));
        if (s?["logg"] is { } log) page.Children.Add(SendLog(log));
        if (s?["signer"] is { } sign) page.Children.Add(Sign(sign));

        var mp = Maskinporten(s?["maskinporten"]);
        if (s.B("oppsett_foerst")) page.Children.Add(mp);
        page.Children.Add(Gap(Ui.H3(s.S("hva_tittel")), 8));
        foreach (var r in s.A("rader")) page.Children.Add(SendRow(r));
        if (!s.B("oppsett_foerst")) page.Children.Add(mp);
        return page;
    }

    private UIElement SendLog(JsonNode log)
    {
        var s = Ui.Stack(6);
        var head = Ui.Row(10, Ui.H3(log.S("tittel")));
        if (log.Maybe("sender") is { } sending)
        {
            head.Children.Add(new ProgressRing { IsActive = true, Width = 18, Height = 18, VerticalAlignment = VerticalAlignment.Center });
            head.Children.Add(Ui.Text(sending, "EkornDim"));
        }
        s.Children.Add(head);
        foreach (var l in log.A("linjer"))
        {
            var t = Ui.Text(l.S("tekst"), l.B("feil") ? "EkornError" : null, Math.Round(Ui.Base * 0.9));
            t.FontFamily = Ui.Mono;
            s.Children.Add(t);
        }
        var text = log.S("tekst");
        s.Children.Add(Gap(Ui.Buttons(Ui.Button(log["kopier"].S("knapp"), () => { Copy(text); copiedNote = "send"; local++; Render(); }, help: log["kopier"].S("hjelp"))), 6));
        if (copiedNote == "send") { s.Children.Add(Ui.Small(Text("felles.kopiert"), "EkornSuccess")); copiedNote = null; }
        return Ui.Card(s, 18);
    }

    private UIElement Sign(JsonNode sign)
    {
        var url = sign.S("url");
        var failed = sign.S("aapnet_ikke");
        var s = Ui.Stack(8, Ui.H3(sign.S("tittel")), Ui.Para(sign.S("tekst")),
            Ui.Buttons(Ui.Button(sign.S("knapp"), async () => { if (!await OpenUrl(url)) Fault(failed); }, accent: true)));
        return Ui.Card(s, 18);
    }

    private UIElement SendRow(JsonNode r)
    {
        var hva = r.S("hva");
        var s = Ui.Stack(8);
        var head = new Grid { ColumnSpacing = 12 };
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var sign = new Grid { Width = 20, Height = 20, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 2, 0, 0) };
        sign.Children.Add(Ui.Dot(r.B("paa_ordentlig") ? "success" : "dim", 18));
        if (r.B("paa_ordentlig"))
        {
            var tick = Ui.Icon("\uE73E", 10);
            tick.Foreground = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.White);
            tick.HorizontalAlignment = HorizontalAlignment.Center; tick.VerticalAlignment = VerticalAlignment.Center;
            sign.Children.Add(tick);
        }
        head.Children.Add(sign);
        var title = Ui.H3(r.S("tittel"));
        Grid.SetColumn(title, 1); head.Children.Add(title);
        var badge = Ui.Badge(r["merke"].S("tekst"), r["merke"].S("klasse"));
        Grid.SetColumn(badge, 2); head.Children.Add(badge);
        s.Children.Add(head);
        s.Children.Add(Ui.Text(r.S("til"), "EkornDim"));
        if (r.Maybe("kvittering") is { } receipt) s.Children.Add(Ui.Para(receipt, "EkornSuccess"));
        if (r.Maybe("filer_tittel") is { } ft)
        {
            var files = Ui.Stack(2, Ui.Small(ft, null));
            foreach (var f in r.Strings("filer")) { var t = Ui.Small(f); t.FontFamily = Ui.Mono; files.Children.Add(t); }
            s.Children.Add(files);
        }
        if (r?["merknad"] is { } note) s.Children.Add(Ui.Para(note.S("tekst"), note.S("klasse") == "warning" ? "EkornWarning" : "EkornDim"));
        if (r?["usikker"] is { } u)
        {
            var inbox = u.S("innboks");
            var on = u.B("aktiv");
            var yes = Ui.Button(u.S("ligger_der"), () => Run("send_avklar", Args(("aar", Year), ("hva", hva), ("ligger_der", true))));
            var no = Ui.Button(u.S("ligger_ikke_der"), () => Run("send_avklar", Args(("aar", Year), ("hva", hva), ("ligger_der", false))));
            yes.IsEnabled = no.IsEnabled = on;
            s.Children.Add(Ui.Bar(u.S("tekst"), InfoBarSeverity.Warning));
            s.Children.Add(Ui.Buttons(Ui.Link(u.S("aapne_innboks"), async () => await OpenUrl(inbox)), yes, no));
        }
        if (r?["knapp"] is { } k)
        {
            var b = Ui.Button(k.S("tekst"), () => Run("dialog", Args(("hva", "send"), ("aar", Year), ("dokument", hva)), rr => { if (rr.B("ok")) _ = ShowDialog(rr["result"]!); }), accent: k.B("framhevet"));
            b.IsEnabled = k.B("aktiv");
            s.Children.Add(Gap(Ui.Buttons(b), 4));
        }
        if (r.Maybe("rettes_i_altinn") is { } fix) s.Children.Add(Ui.Small(fix));
        if (r?["signer"] is { } sg) s.Children.Add(Sign(sg));
        return Ui.Card(s, 18);
    }

    private UIElement Maskinporten(JsonNode? m)
    {
        var s = Ui.Stack(10);
        var head = new Grid();
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(Ui.H3(m.S("tittel")));
        var badge = Ui.Badge(m["status"].S("tekst"), m["status"].S("klasse"));
        Grid.SetColumn(badge, 1); head.Children.Add(badge);
        s.Children.Add(head);

        var felt = m?["felt"];
        UIElement Fields()
        {
            var id = new TextBox { Header = felt.S("klient_id"), Text = clientId, MinWidth = 280, IsEnabled = felt.B("aktiv") };
            var k = new TextBox { Header = felt.S("kid"), Text = kid, MinWidth = 280, IsEnabled = felt.B("aktiv") };
            id.TextChanged += (_, _) => clientId = id.Text;
            k.TextChanged += (_, _) => kid = k.Text;
            var save = Ui.Button(felt.S("lagre"), () => Run("send_lagre_klient", Args(("klient_id", clientId.Trim()), ("kid", kid.Trim()))), accent: felt.B("framhevet"));
            save.IsEnabled = felt.B("aktiv");
            return Ui.Stack(10, Ui.Buttons(id, k), save);
        }
        var proev = m?["proev"];
        Button Try()
        {
            var b = Ui.Button(proev.S("knapp"), () => Run("send_proev"), help: proev.S("hjelp"));
            b.IsEnabled = proev.B("aktiv");
            return b;
        }

        if (m.B("klar"))
        {
            s.Children.Add(Ui.Text(m.S("oppsatt")));
            if (m?["miljovalg"] is { } mv)
            {
                var combo = new ComboBox { MinWidth = 200, IsEnabled = mv.B("aktiv"), FontSize = Ui.Base };
                var options = mv.A("valg").ToList();
                foreach (var o in options) combo.Items.Add(o.S("navn"));
                combo.SelectedIndex = options.FindIndex(o => o.S("miljo") == mv.S("valgt"));
                combo.SelectionChanged += (_, _) =>
                {
                    if (combo.SelectedIndex < 0 || options[combo.SelectedIndex].S("miljo") == mv.S("valgt")) return;
                    Run("send_miljo", Args(("miljo", options[combo.SelectedIndex].S("miljo"))));
                    // Until the helper says it has changed, the choice is the one in the state.
                    local++;
                };
                var label = Ui.Text(mv.S("ledetekst"), null, Ui.Base, false);
                label.VerticalAlignment = VerticalAlignment.Center;
                s.Children.Add(Ui.Row(12, label, combo));
            }
            s.Children.Add(Ui.Buttons(Try()));
            if (Ui.Note(m?["svar"]) is { } svar) s.Children.Add(svar);
            s.Children.Add(new Expander { Header = m.S("endre_klient"), Content = Fields(), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch });
            if (m.Maybe("filer") is { } files) s.Children.Add(Ui.Small(files));
        }
        else
        {
            s.Children.Add(Ui.Para(m.S("hva")));
            var st = m?["steg"];
            s.Children.Add(Ui.Para(st.S("noekkel")));
            if (st?["lag_noekkel"] is { } make)
            {
                var b = Ui.Button(make.S("knapp"), () => Run("send_lag_noekkel"), accent: true);
                b.IsEnabled = make.B("aktiv");
                s.Children.Add(Ui.Buttons(b));
            }
            if (st.Maybe("noekkel_finnes") is { } has) s.Children.Add(Ui.Para("✓  " + has, "EkornSuccess"));
            s.Children.Add(Ui.Para(st.S("klient")));
            s.Children.Add(Ui.Para(st.S("last_opp")));
            s.Children.Add(Ui.Para(st.S("id")));
            s.Children.Add(Fields());
            if (st.Maybe("grunn") is { } why) s.Children.Add(Ui.Bar(why, InfoBarSeverity.Error));
            s.Children.Add(Ui.Para(st.S("proev")));
            s.Children.Add(Ui.Buttons(Try()));
            if (Ui.Note(m?["svar"]) is { } svar) s.Children.Add(svar);
            s.Children.Add(Ui.Small(st.S("les_mer")));
        }
        return Ui.Card(s, 18);
    }
}
