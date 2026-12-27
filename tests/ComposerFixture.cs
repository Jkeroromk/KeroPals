// CI-only desktop fixture. The job compiles this under a test directory with
// one of the allowed host filenames. It is never included in the installer.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

internal static class ComposerFixture {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left,Top,Right,Bottom; }
    delegate bool Visitor(IntPtr window, IntPtr data);
    [DllImport("user32")] static extern bool EnumWindows(Visitor visit, IntPtr data);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out int pid);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] static extern bool SetProcessDPIAware();

    static bool HasLayer(int app, TextBox box) {
        Rect input;
        if(!GetWindowRect(box.Handle,out input))return false;
        bool found=false;
        EnumWindows(delegate(IntPtr w,IntPtr _){
            int id;
            GetWindowThreadProcessId(w,out id);
            Rect r;
            if(id==app && IsWindowVisible(w) && GetWindowRect(w,out r)
                && r.Left<=input.Left && r.Right>=input.Right && r.Top<=input.Top && r.Bottom>=input.Bottom
                && r.Bottom-r.Top<280 && r.Right-r.Left<850)found=true;
            return !found;
        },IntPtr.Zero);
        return found;
    }
    static void Pump(int ms){
        var timer=Stopwatch.StartNew();
        while(timer.ElapsedMilliseconds<ms){Application.DoEvents();Thread.Sleep(10);}
    }
    static void Type(Form form,TextBox box) {
        if(GetForegroundWindow()!=form.Handle || !box.Focused)throw new Exception("Fixture lacks focus");
        SendKeys.SendWait("x");
        Pump(90);
        if(GetForegroundWindow()!=form.Handle || !box.Focused)throw new Exception("Overlay stole focus");
    }
    [STAThread] static int Main(string[] args) {
        SetProcessDPIAware();
        using(var app=Process.Start(args[0]))
        using(var form=new Form()){
            try{
                Pump(8500);
                if(app.HasExited)throw new Exception("Desktop app stopped");
                form.Text="Local UIA test fixture";
                form.SetBounds(60,60,760,500);
                form.StartPosition=FormStartPosition.Manual;
                var editor=new TextBox{Left=70,Top=340,Width=600,Height=64,Multiline=true};
                var other=new TextBox{Left=70,Top=40,Width=600};
                form.Controls.Add(editor);form.Controls.Add(other);
                form.Show();form.Activate();SetForegroundWindow(form.Handle);editor.Focus();
                Pump(900);
                if(HasLayer(app.Id,editor))throw new Exception("Effect before editing");
                bool seen=false;
                for(int i=0;i<5;i++){
                    Type(form,editor);
                    seen|=HasLayer(app.Id,editor);
                }
                if(!seen)throw new Exception("No caret layer over the focused mock composer");
                Pump(750);
                if(HasLayer(app.Id,editor))throw new Exception("Effect did not expire");
                other.Focus();Pump(300);Type(form,other);
                if(HasLayer(app.Id,other)||HasLayer(app.Id,editor))throw new Exception("Non-composer activation");
                Console.WriteLine("Windows UIA fixture passed: live typing, click-through focus, expiry, unrelated field");
                return 0;
            }finally{
                if(!app.HasExited){app.Kill();app.WaitForExit();}
            }
        }
    }
}
