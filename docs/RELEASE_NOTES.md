Limbo 0.2.2 improves Windows window controls and WebView2 crash recovery.

- Windows handles the dark title bar, maximize and restore buttons, resize edges, and Snap Layouts directly.
- If WebView2 exits after startup, Limbo shows a native message with a working Close button and records the failure in its startup log.
- On a PC where the RivaTuner Statistics Server overlay crashed WebView2, the workaround is to set Application detection level to None for msedgewebview2.exe in RTSS and reopen Limbo normally. No administrator launch is needed for Limbo.

Use **Check for updates** in Limbo, or run your preferred setup executable. The lightweight build uses an existing LibreOffice installation for Office previews. The full build includes the converter and offline WebView2 installer.
