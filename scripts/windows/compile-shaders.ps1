# Compiles gpui's shaders.hlsl beside this script into cso\, as gpui's build script does with fxc.exe, using the compiler DLL every Windows install ships.
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class ShaderCompiler {
    [DllImport("d3dcompiler_47.dll", CharSet = CharSet.Unicode)]
    public static extern int D3DCompileFromFile(string file, IntPtr defines, IntPtr include,
        [MarshalAs(UnmanagedType.LPStr)] string entry, [MarshalAs(UnmanagedType.LPStr)] string target,
        uint flags1, uint flags2, out IntPtr code, out IntPtr errors);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr GetPointer(IntPtr self);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate UIntPtr GetSize(IntPtr self);
    public static byte[] Bytes(IntPtr blob) {
        IntPtr table = Marshal.ReadIntPtr(blob);
        var pointer = (GetPointer)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(table, 3 * IntPtr.Size), typeof(GetPointer));
        var size = (GetSize)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(table, 4 * IntPtr.Size), typeof(GetSize));
        var bytes = new byte[(int)size(blob)];
        Marshal.Copy(pointer(blob), bytes, 0, bytes.Length);
        return bytes;
    }
}
"@
$ErrorActionPreference = 'Stop'
$source = Join-Path $PSScriptRoot 'shaders.hlsl'
$output = New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot 'cso')
$standardInclude = [IntPtr]1
$optimizationLevel3 = 0x8000
foreach ($module in 'quad', 'opaque_quad', 'shadow', 'path_tile', 'underline', 'monochrome_sprite', 'subpixel_sprite', 'polychrome_sprite') {
    foreach ($stage in @('vertex', 'vs'), @('fragment', 'ps')) {
        $entry = "${module}_$($stage[0])"
        $code = [IntPtr]::Zero
        $errors = [IntPtr]::Zero
        $result = [ShaderCompiler]::D3DCompileFromFile($source, [IntPtr]::Zero, $standardInclude, $entry, "$($stage[1])_4_1", $optimizationLevel3, 0, [ref]$code, [ref]$errors)
        if ($result -ne 0) {
            $message = if ($errors -ne [IntPtr]::Zero) { [Text.Encoding]::ASCII.GetString([ShaderCompiler]::Bytes($errors)) }
            throw "$entry failed (0x$($result.ToString('x'))): $message"
        }
        [IO.File]::WriteAllBytes((Join-Path $output "${module}_$($stage[1]).cso"), [ShaderCompiler]::Bytes($code))
    }
}
