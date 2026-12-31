; The setup program of BarSmooth, for Inno Setup 6. Build it with scripts\kurulum-derle.ps1, which passes the defines below.
;
; It is a thin wrapper around the program's own installer: it carries smooth.exe, lets it end a running copy (--quit) and then
; install itself (--install), which copies it to %LOCALAPPDATA%\Programs\Smooth, writes the shortcut and the entry in Installed
; apps, and starts it. The program also owns uninstalling, so this setup writes no uninstaller and no entry of its own.

#ifndef AppVersion
  #error Pass the version, as /DAppVersion=0.7.1-bar.11
#endif
#ifndef AppVersionNumeric
  #error Pass the numeric version, as /DAppVersionNumeric=0.7.1.11
#endif
; Relative paths are relative to this script.
#ifndef SourceExe
  #define SourceExe "..\target\surum\release\smooth.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\target\surum"
#endif

[Setup]
AppId={{E90DEBC9-2C68-4952-B402-C81E899F05A1}
AppName=BarSmooth
AppVersion={#AppVersion}
AppVerName=BarSmooth {#AppVersion}
AppPublisher=BarSmooth
AppPublisherURL=https://github.com/felicrutter/BarSmooth
AppSupportURL=https://github.com/felicrutter/BarSmooth
AppUpdatesURL=https://github.com/felicrutter/BarSmooth
VersionInfoVersion={#AppVersionNumeric}
VersionInfoProductVersion={#AppVersionNumeric}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
VersionInfoCompany=BarSmooth
VersionInfoDescription=BarSmooth Setup
VersionInfoProductName=BarSmooth
; Per user, without asking for admin rights.
PrivilegesRequired=lowest
; The program counts itself as installed only in exactly this folder, so it cannot be chosen.
DefaultDirName={localappdata}\Programs\Smooth
DisableDirPage=yes
DisableProgramGroupPage=yes
; The program writes the one entry in Installed apps (shown as "BarSmooth", key "Smooth") and removes itself from there.
Uninstallable=no
CreateUninstallRegKey=no
; The program ends a running copy itself (--quit); the Restart Manager must not close other apps.
CloseApplications=no
RestartApplications=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
WizardStyle=modern
SetupIconFile=..\crates\shell\res\smooth.ico
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=BarSmooth-Setup-{#AppVersion}
; The language follows the language of Windows, without a question. English is first, so it is the one when neither fits.
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[Files]
; Not copied into place by the setup: PrepareToInstall takes it out to {tmp} and lets it install itself.
Source: "{#SourceExe}"; Flags: dontcopy

[CustomMessages]
en.StatusTitle=Installing BarSmooth
en.StatusDescription=Please wait while BarSmooth is installed.
en.StatusQuit=Closing BarSmooth if it is running...
en.StatusInstall=Installing BarSmooth...
en.StartFailed=BarSmooth could not be started to install itself: %1
en.InstallFailed=BarSmooth was not installed. Setup did not finish; the reason was shown in the message before this one.
en.FinishedText=BarSmooth is installed and already running.%n%nTo remove it, open Settings › Apps › Installed apps and choose BarSmooth.
tr.StatusTitle=BarSmooth kuruluyor
tr.StatusDescription=BarSmooth kurulurken lütfen bekleyin.
tr.StatusQuit=BarSmooth çalışıyorsa kapatılıyor...
tr.StatusInstall=BarSmooth kuruluyor...
tr.StartFailed=BarSmooth kendini kurmak için başlatılamadı: %1
tr.InstallFailed=BarSmooth kurulmadı. Kurulum tamamlanmadı; nedeni bundan önceki iletide gösterildi.
tr.FinishedText=BarSmooth kuruldu ve şu an çalışıyor.%n%nKaldırmak için Ayarlar › Uygulamalar › Yüklü uygulamalar bölümünü açıp BarSmooth'u seçin.

[Code]
var
  StatusPage: TOutputProgressWizardPage;

procedure InitializeWizard;
begin
  StatusPage := CreateOutputProgressPage(CustomMessage('StatusTitle'), CustomMessage('StatusDescription'));
end;

procedure ShowStatus(const Text: String);
begin
  if not WizardSilent then
  begin
    StatusPage.SetText(Text, '');
    StatusPage.Show;
  end;
end;

// Runs before the Installing page. A message returned here stops the wizard on the Preparing page, and makes a silent setup
// end with exit code 7.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Exe: String;
  Code: Integer;
begin
  Result := '';
  ExtractTemporaryFile('smooth.exe');
  Exe := ExpandConstant('{tmp}\smooth.exe');
  try
    // Ends a running copy, wherever it runs from, and comes back when it is gone. When none runs it has nothing to do; its result
    // does not matter, since --install checks again that the installed file is free.
    ShowStatus(CustomMessage('StatusQuit'));
    Exec(Exe, '--quit', '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code);
    // Shows its own message box with the reason when it fails, and then ends with 1. On success it has started the installed copy.
    ShowStatus(CustomMessage('StatusInstall'));
    if not Exec(Exe, '--install', '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
      Result := FmtMessage(CustomMessage('StartFailed'), [SysErrorMessage(Code)])
    else if Code <> 0 then
      Result := CustomMessage('InstallFailed');
  finally
    if not WizardSilent then
      StatusPage.Hide;
  end;
  if Result <> '' then
    Log('BarSmooth install failed: ' + Result);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    WizardForm.FinishedLabel.Caption := CustomMessage('FinishedText');
end;
