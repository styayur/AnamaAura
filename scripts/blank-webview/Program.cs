// Standalone CI control. No product pages, IPC, providers or user profile.
using System;
using System.IO;
using System.Windows.Forms;
using Microsoft.Web.WebView2.WinForms;

class BlankControl {
    [STAThread]
    static int Main() {
        int status = 1;
        using (var window = new Form())
        using (var view = new WebView2())
        using (var timer = new Timer { Interval = 10000 }) {
            view.CreationProperties = new CoreWebView2CreationProperties {
                UserDataFolder = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "profile")
            };
            window.ShowInTaskbar = false;
            window.Controls.Add(view);
            view.Dock = DockStyle.Fill;
            view.NavigationCompleted += (sender, e) => {
                if (!e.IsSuccess || view.Source.AbsoluteUri != "about:blank") {
                    window.Close();
                    return;
                }
                timer.Start();
            };
            timer.Tick += (sender, e) => { status = 0; window.Close(); };
            window.Shown += (sender, e) => { view.Source = new Uri("about:blank"); };
            Application.Run(window);
        }
        return status;
    }
}
