; Register Limbo as an available PDF reader without writing .pdf's default
; value or Windows' protected UserChoice. These are per-user registrations.
!macro LIMBO_REGISTER EXT PROGID DESCRIPTION
  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "${DESCRIPTION}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${PROGID}" ""
  WriteRegStr HKCU "Software\Classes\Applications\${MAINBINARYNAME}.exe\SupportedTypes" ".${EXT}" ""
  WriteRegStr HKCU "Software\Limbo\Capabilities\FileAssociations" ".${EXT}" "${PROGID}"
!macroend

!macro LIMBO_UNREGISTER EXT PROGID
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${PROGID}"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${EXT}\OpenWithProgids"
  DeleteRegKey HKCU "Software\Classes\${PROGID}"
!macroend

!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "$INSTDIR\limbo.exe"
    !insertmacro CheckIfAppIsRunning "$INSTDIR\limbo.exe" "${PRODUCTNAME}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro LIMBO_REGISTER "pdf" "Limbo.PDF" "PDF document"
  !insertmacro LIMBO_REGISTER "pptx" "Limbo.PPTX" "PowerPoint presentation"
  !insertmacro LIMBO_REGISTER "docx" "Limbo.DOCX" "Word document"
  !insertmacro LIMBO_REGISTER "xlsx" "Limbo.XLSX" "Excel workbook"
  !insertmacro LIMBO_REGISTER "png" "Limbo.PNG" "PNG image"
  !insertmacro LIMBO_REGISTER "jpg" "Limbo.JPG" "JPEG image"
  !insertmacro LIMBO_REGISTER "jpeg" "Limbo.JPEG" "JPEG image"
  !insertmacro LIMBO_REGISTER "webp" "Limbo.WEBP" "WebP image"
  !insertmacro LIMBO_REGISTER "bmp" "Limbo.BMP" "Bitmap image"
  !insertmacro LIMBO_REGISTER "gif" "Limbo.GIF" "GIF image"
  !insertmacro LIMBO_REGISTER "txt" "Limbo.TXT" "Text document"
  !insertmacro LIMBO_REGISTER "md" "Limbo.MD" "Markdown document"
  !insertmacro LIMBO_REGISTER "markdown" "Limbo.Markdown" "Markdown document"
  ; Preserve any existing UserChoice pointing at Applications\limbo.exe.
  ReadRegStr $0 HKCU "Software\Classes\Applications\limbo.exe\shell\open\command" ""
  ${If} $0 == '$\"$INSTDIR\limbo.exe$\" $\"%1$\"'
    WriteRegStr HKCU "Software\Classes\Applications\limbo.exe\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
    WriteRegStr HKCU "Software\Classes\Applications\limbo.exe" "NoOpenWith" ""
  ${EndIf}
  WriteRegStr HKCU "Software\Classes\Applications\${MAINBINARYNAME}.exe" "FriendlyAppName" "Limbo Document Reader"
  WriteRegStr HKCU "Software\Classes\Applications\${MAINBINARYNAME}.exe\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  WriteRegStr HKCU "Software\Limbo\Capabilities" "ApplicationName" "Limbo Document Reader"
  WriteRegStr HKCU "Software\Limbo\Capabilities" "ApplicationDescription" "Read PDFs, Office documents, images, and text"
  WriteRegStr HKCU "Software\RegisteredApplications" "Limbo" "Software\Limbo\Capabilities"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro LIMBO_UNREGISTER "pdf" "Limbo.PDF"
  !insertmacro LIMBO_UNREGISTER "pptx" "Limbo.PPTX"
  !insertmacro LIMBO_UNREGISTER "docx" "Limbo.DOCX"
  !insertmacro LIMBO_UNREGISTER "xlsx" "Limbo.XLSX"
  !insertmacro LIMBO_UNREGISTER "png" "Limbo.PNG"
  !insertmacro LIMBO_UNREGISTER "jpg" "Limbo.JPG"
  !insertmacro LIMBO_UNREGISTER "jpeg" "Limbo.JPEG"
  !insertmacro LIMBO_UNREGISTER "webp" "Limbo.WEBP"
  !insertmacro LIMBO_UNREGISTER "bmp" "Limbo.BMP"
  !insertmacro LIMBO_UNREGISTER "gif" "Limbo.GIF"
  !insertmacro LIMBO_UNREGISTER "txt" "Limbo.TXT"
  !insertmacro LIMBO_UNREGISTER "md" "Limbo.MD"
  !insertmacro LIMBO_UNREGISTER "markdown" "Limbo.Markdown"
  ReadRegStr $0 HKCU "Software\Classes\Applications\limbo.exe\shell\open\command" ""
  ${If} $0 == '$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\"'
    DeleteRegKey HKCU "Software\Classes\Applications\limbo.exe"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\Applications\${MAINBINARYNAME}.exe"
  DeleteRegKey HKCU "Software\Limbo\Capabilities"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Limbo"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
