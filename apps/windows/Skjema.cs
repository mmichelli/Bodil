using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Ekorn;

/// The company in a form, and the settings.
public sealed partial class MainWindow
{
    private Action<string, JsonNode>? skjemaJob;   // the open form hears its search and fetch

    private void SkjemaJobDone(string job, JsonNode e) => skjemaJob?.Invoke(job, e);

    private async Task Skjema(JsonNode d)
    {
        var boxes = new Dictionary<string, Control>();
        var faults = new Dictionary<string, TextBlock>();
        var posts = new List<Dictionary<string, TextBox>>();
        var postPanel = Ui.Stack(12);
        var postFaults = Ui.Small("", "EkornError");
        postFaults.Visibility = Visibility.Collapsed;
        var note = new InfoBar { IsOpen = false, Severity = InfoBarSeverity.Error, IsClosable = false };
        var balance = Ui.Text("", null, Ui.Base);
        var timer = DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromMilliseconds(350);
        timer.IsRepeating = false;

        string Value(Control c) => c switch { TextBox t => t.Text, PasswordBox p => p.Password, _ => "" };
        JsonObject Fields() { var o = new JsonObject(); foreach (var (id, c) in boxes) o[id] = Value(c); return o; }
        JsonArray Posts() { var a = new JsonArray(); foreach (var p in posts) { var o = new JsonObject(); foreach (var (id, t) in p) o[id] = t.Text; a.Add(o); } return a; }
        void Balance(JsonNode? b)
        {
            if (b is null) return;
            balance.Text = b.S("tekst");
            balance.Style = Ui.St(b.B("gaar_opp") ? "EkornSuccess" : "EkornWarning");
        }
        void Check() => core.Send("skjema_sjekk", Args(("felt", Fields()), ("poster", Posts())), r =>
        {
            if (!r.B("ok") || r["result"] is not { } res) return;
            foreach (var f in faults.Values) { f.Text = ""; f.Visibility = Visibility.Collapsed; }
            var forPosts = new List<string>();
            foreach (var f in res.A("feil"))
            {
                if (faults.TryGetValue(f.S("id"), out var t)) { t.Text = f.S("tekst"); t.Visibility = Visibility.Visible; }
                else forPosts.Add(f.S("tekst"));
            }
            postFaults.Text = string.Join("\n", forPosts);
            postFaults.Visibility = forPosts.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
            note.Message = res.S("melding");
            note.IsOpen = res.Maybe("melding") is not null;
            Balance(res["balanse"]);
        });
        timer.Tick += (_, _) => Check();
        void Changed() { timer.Stop(); timer.Start(); }

        UIElement Field(JsonNode f, Action<Control> keep)
        {
            Control c;
            if (f.S("slag") == "hemmelig")
            {
                // The national identity number: not shown while it is typed, and never logged.
                var p = new PasswordBox { Header = f.S("ledetekst") };
                p.PasswordChanged += (_, _) => Changed();
                c = p;
            }
            else
            {
                var t = new TextBox { Header = f.S("ledetekst") };
                if (f.S("slag") == "tall") t.InputScope = new Microsoft.UI.Xaml.Input.InputScope { Names = { new Microsoft.UI.Xaml.Input.InputScopeName(Microsoft.UI.Xaml.Input.InputScopeNameValue.Number) } };
                if (f.S("slag") == "epost") t.InputScope = new Microsoft.UI.Xaml.Input.InputScope { Names = { new Microsoft.UI.Xaml.Input.InputScopeName(Microsoft.UI.Xaml.Input.InputScopeNameValue.EmailSmtpAddress) } };
                t.TextChanged += (_, _) => Changed();
                c = t;
            }
            keep(c);
            var fault = Ui.Small("", "EkornError");
            fault.Visibility = Visibility.Collapsed;
            faults[f.S("id")] = fault;
            return Ui.Stack(4, c, fault);
        }

        // --- finding the company in Brønnøysundregistrene ---
        var search = new TextBox { PlaceholderText = d.S("sokefelt"), MinWidth = 320 };
        var status = Ui.Small("");
        var hits = Ui.Stack(6);
        void Search()
        {
            hits.Children.Clear();
            core.Send("skjema_sok", Args(("tekst", search.Text.Trim())), r =>
            {
                status.Text = r.B("ok") ? r["result"].S("status") : r.S("error");
                status.Style = Ui.St(r.B("ok") ? "EkornDim" : "EkornError");
            });
        }
        search.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) { e.Handled = true; Search(); } };
        var find = Ui.Stack(8, Ui.H3(d.S("finn_tittel")), Ui.Small(d.S("finn_beskrivelse")),
            Ui.Row(8, search, Ui.Button(d.S("sok"), Search)), status, hits);

        skjemaJob = (job, e) =>
        {
            if (job == "skjema_sok")
            {
                hits.Children.Clear();
                if (!e.B("ok")) { status.Text = e.S("error"); status.Style = Ui.St("EkornError"); return; }
                status.Text = e["result"].S("status");
                status.Style = Ui.St("EkornDim");
                foreach (var t in e["result"].A("treff"))
                {
                    var org = t.S("org_nummer");
                    var name = t.S("navn");
                    var head = Ui.Text(name, null, Ui.Base, false);
                    head.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
                    var g = new Grid { ColumnSpacing = 12 };
                    g.ColumnDefinitions.Add(new ColumnDefinition());
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                    g.Children.Add(Ui.Stack(2, head, Ui.Small($"{org} · {t.S("under")}")));
                    var pick = Ui.Button(d.S("velg"), () => core.Send("skjema_hent", Args(("org_nummer", org), ("navn", name), ("felt", Fields()), ("poster", Posts())), r =>
                    {
                        if (r.B("ok")) status.Text = r["result"].S("status");
                    }));
                    pick.VerticalAlignment = VerticalAlignment.Center;
                    Grid.SetColumn(pick, 1); g.Children.Add(pick);
                    hits.Children.Add(Ui.Card(g, 10));
                }
            }
            else if (job == "skjema_hent")
            {
                if (!e.B("ok")) { status.Text = e.S("error"); status.Style = Ui.St("EkornError"); return; }
                var res = e["result"];
                if (res?["felt"] is JsonObject got)
                    foreach (var (id, v) in got)
                        if (boxes.TryGetValue(id, out var c) && v is JsonValue jv && jv.TryGetValue<string>(out var s))
                        {
                            if (c is TextBox t) t.Text = s; else if (c is PasswordBox p) p.Password = s;
                        }
                hits.Children.Clear();
                status.Text = res.S("linje");
                status.Style = Ui.St(res.B("merk") ? "EkornWarning" : "EkornDim");
                Balance(res?["balanse"]);
            }
        };

        // --- the groups, and the shares the company owns ---
        var form = Ui.Stack(18, note, Ui.Card(find, 14));
        foreach (var g in d.A("grupper"))
        {
            var group = Ui.Stack(10, Ui.H3(g.S("tittel")));
            if (g.Maybe("beskrivelse") is { } about) group.Children.Add(Ui.Small(about));
            foreach (var f in g.A("felt")) group.Children.Add(Field(f, c => boxes[f.S("id")] = c));
            form.Children.Add(group);
        }
        var titles = d.Strings("post_titler").ToList();
        var postFields = d.A("postfelt").ToList();
        void AddPost()
        {
            var one = new Dictionary<string, TextBox>();
            var block = Ui.Stack(8, Ui.Label(posts.Count < titles.Count ? titles[posts.Count] : $"{posts.Count + 1}"));
            foreach (var f in postFields)
            {
                var t = new TextBox { Header = f.S("ledetekst") };
                t.TextChanged += (_, _) => Changed();
                one[f.S("id")] = t;
                block.Children.Add(t);
            }
            posts.Add(one);
            postPanel.Children.Add(Ui.Card(block, 14));
        }
        var postGroup = Ui.Stack(10, Ui.H3(d.S("poster_tittel")), Ui.Small(d.S("poster_beskrivelse")), postPanel, postFaults,
            Ui.Buttons(Ui.Button(d.S("ny_post"), () => { AddPost(); Changed(); })));
        form.Children.Add(postGroup);
        form.Children.Add(balance);
        Balance(d["balanse"]);

        var dialog = NewDialog(d.S("tittel"), new ScrollViewer { Content = form, MaxHeight = 620, Padding = new Thickness(0, 0, 16, 0) }, d.S("lagre"), d.S("avbryt"), width: 680);
        var template = false;
        // The long "only the template" choice is a link under the form, not a third button.
        form.Children.Add(Ui.Link(d.S("bare_malen"), () => { template = true; dialog.Hide(); }));
        dialog.PrimaryButtonClick += async (_, args) =>
        {
            var wait = args.GetDeferral();
            var r = await core.Ask("skjema_lagre", Args(("felt", Fields()), ("poster", Posts())));
            if (!r.B("ok")) { args.Cancel = true; note.Message = r.S("error"); note.IsOpen = true; }
            wait.Complete();
        };
        try { await ShowAsync(dialog); }
        finally { skjemaJob = null; timer.Stop(); }
        if (template) Run("lag_selskap");
    }

    private async Task Settings(JsonNode d)
    {
        var hide = d.Strings("hide").ToList();
        var note = new InfoBar { IsOpen = false, Severity = InfoBarSeverity.Error, IsClosable = true };
        void Change(string felt, JsonNode? value) => core.Send("innstillinger", Args(("endring", new JsonObject { [felt] = value })), r =>
        {
            note.IsOpen = !r.B("ok");
            note.Message = r.S("error");
        });

        var form = Ui.Stack(22, note);
        foreach (var g in d.A("grupper"))
        {
            var group = Ui.Stack(12);
            if (g.Maybe("tittel") is { } title) group.Children.Add(Ui.H3(title));
            if (g.Maybe("beskrivelse") is { } about) group.Children.Add(Ui.Small(about));
            foreach (var f in g.A("felt"))
            {
                var felt = f.S("felt");
                var label = Ui.Text(f.S("navn"), null, Ui.Base, false);
                var words = Ui.Stack(2, label);
                if (f.Maybe("hjelp") is { } help) words.Children.Add(Ui.Small(help));
                FrameworkElement control;
                switch (f.S("slag"))
                {
                    case "valg":
                    {
                        var c = new ComboBox { MinWidth = 200 };
                        var options = f.A("valg").ToList();
                        foreach (var o in options) c.Items.Add(o.S("navn"));
                        c.SelectedIndex = options.FindIndex(o => o.S("verdi") == f.S("verdi"));
                        c.SelectionChanged += (_, _) => { if (c.SelectedIndex >= 0) Change(felt, options[c.SelectedIndex].S("verdi")); };
                        control = c;
                        break;
                    }
                    case "tall":
                    {
                        var n = new NumberBox
                        {
                            Minimum = f.D("minst"), Maximum = f.D("mest"), SmallChange = f.D("steg"), LargeChange = f.D("steg") * 5, Value = f.D("verdi"),
                            SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline, MinWidth = 160,
                            NumberFormatter = new Windows.Globalization.NumberFormatting.DecimalFormatter { FractionDigits = f.D("steg") < 1 ? 2 : 0, IntegerDigits = 1 },
                        };
                        n.ValueChanged += (_, e) => { if (!double.IsNaN(e.NewValue) && e.NewValue != e.OldValue) Change(felt, e.NewValue); };
                        control = n;
                        break;
                    }
                    case "bryter":
                    {
                        var t = new ToggleSwitch { IsOn = f.B("verdi"), OnContent = "", OffContent = "", MinWidth = 0 };
                        var skjul = f.Maybe("skjul");
                        t.Toggled += (_, _) =>
                        {
                            if (skjul is null) { Change(felt, t.IsOn); return; }
                            hide.Remove(skjul);
                            if (!t.IsOn) hide.Add(skjul);
                            Change("hide", new JsonArray(hide.Select(h => (JsonNode)JsonValue.Create(h)!).ToArray()));
                        };
                        control = t;
                        break;
                    }
                    default:
                    {
                        var t = new TextBox { Text = f.S("verdi"), MinWidth = 200 };
                        var was = t.Text;
                        void Commit() { if (t.Text != was) { was = t.Text; Change(felt, t.Text.Trim()); } }
                        t.LostFocus += (_, _) => Commit();
                        t.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) { e.Handled = true; Commit(); } };
                        control = t;
                        break;
                    }
                }
                control.VerticalAlignment = VerticalAlignment.Center;
                var row = new Grid { ColumnSpacing = 16 };
                row.ColumnDefinitions.Add(new ColumnDefinition());
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                row.Children.Add(words);
                Grid.SetColumn(control, 1); row.Children.Add(control);
                group.Children.Add(Ui.Card(row, 14));
            }
            if (g?["fil"] is { } fil)
            {
                var path = fil.S("path");
                var open = Ui.Button(fil.S("aapne"), () => core.Send("look_fil", null, async r => { if (r.B("ok")) await OpenFile(r["result"].Maybe("fil") ?? path); }));
                var name = Ui.Text(fil.S("navn"), null, Ui.Base, false);
                var row = new Grid { ColumnSpacing = 16 };
                row.ColumnDefinitions.Add(new ColumnDefinition());
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var pathText = Ui.Small(path);
                pathText.FontFamily = Ui.Mono;
                row.Children.Add(Ui.Stack(2, name, pathText));
                open.VerticalAlignment = VerticalAlignment.Center;
                Grid.SetColumn(open, 1); row.Children.Add(open);
                group.Children.Add(Ui.Card(row, 14));
                if (fil.Maybe("forklaring") is { } why) group.Children.Add(Ui.Small(why));
                if (fil.Maybe("terminal") is { } term) group.Children.Add(Ui.Small(term));
            }
            form.Children.Add(group);
        }
        var dialog = NewDialog(d.S("tittel"), new ScrollViewer { Content = form, MaxHeight = 620, Padding = new Thickness(0, 0, 16, 0) }, close: d.Maybe("lukk") ?? "OK", width: 640);
        await ShowAsync(dialog);
    }
}
