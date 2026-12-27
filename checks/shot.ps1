# Captures one window that belongs to the given process. Never the desktop.
param([int]$ProcId,[string]$Out)
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Runtime.InteropServices;
public static class Cap{[DllImport("user32")]static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);[DllImport("user32")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32")]static extern bool SetProcessDPIAware();struct R{public int l,t,r,b;}
public static string Go(IntPtr h,string o){SetProcessDPIAware();R r;GetWindowRect(h,out r);using(var b=new Bitmap(r.r-r.l,r.b-r.t)){using(var g=Graphics.FromImage(b)){var d=g.GetHdc();var ok=PrintWindow(h,d,2);g.ReleaseHdc(d);b.Save(o);var s="";foreach(var q in new[]{new[]{.68,.35},new[]{.5,.3},new[]{.68,.97},new[]{.025,.75},new[]{.68,.93}}){var c=b.GetPixel((int)(q[0]*b.Width),(int)(q[1]*b.Height));s+=" "+c.R+","+c.G+","+c.B;}return s.Trim();}}}}
'@
[Cap]::Go((Get-Process -Id $ProcId).MainWindowHandle,$Out)
