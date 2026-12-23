$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::InputEncoding = [Text.Encoding]::ASCII
[Console]::OutputEncoding = [Text.Encoding]::ASCII
function Encode([string]$s) {
    return [BitConverter]::ToString([Text.Encoding]::UTF8.GetBytes($s)).Replace('-', '')
}
function Decode([string]$s) {
    if (($s.Length % 2) -ne 0) { throw 'Invalid message' }
    $bytes = New-Object byte[] ($s.Length / 2)
    for ($i = 0; $i -lt $bytes.Length; $i++) {
        $bytes[$i] = [Convert]::ToByte($s.Substring(2 * $i, 2), 16)
    }
    return [Text.Encoding]::UTF8.GetString($bytes)
}
function Reply([string]$s) { [Console]::WriteLine($s); [Console]::Out.Flush() }
$recognizer = $null
$voice = $null
try {
    Add-Type -AssemblyName System.Speech
    $installed = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()
    if ($env:FIBU_COMPANION_MODE -eq 'devices') {
        foreach ($r in $installed) { Reply ('DEVICE|' + (Encode ($r.Culture.Name + ' / ' + $r.Name))) }
        Reply 'DONE'
        exit
    }
    if ($env:FIBU_SPEECH_CULTURE) {
        $selected = $installed | Where-Object { $_.Culture.Name -eq $env:FIBU_SPEECH_CULTURE } | Select-Object -First 1
        if (-not $selected) { throw ('No installed recognizer for ' + $env:FIBU_SPEECH_CULTURE) }
        $recognizer = New-Object System.Speech.Recognition.SpeechRecognitionEngine($selected)
    } else {
        $recognizer = New-Object System.Speech.Recognition.SpeechRecognitionEngine
    }
    $recognizer.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
    $recognizer.InitialSilenceTimeout = [TimeSpan]::FromSeconds(6)
    $recognizer.EndSilenceTimeout = [TimeSpan]::FromMilliseconds(900)
    $recognizer.BabbleTimeout = [TimeSpan]::FromSeconds(2)
    $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $voice.SetOutputToDefaultAudioDevice()
    Reply 'READY'
    while ($null -ne ($line = [Console]::ReadLine())) {
        try {
            if ($line -eq 'QUIT') { Reply 'DONE'; break }
            if ($line -eq 'LISTEN') {
                $result = $null
                try {
                    $recognizer.SetInputToDefaultAudioDevice()
                    $result = $recognizer.Recognize([TimeSpan]::FromSeconds(6))
                } finally { $recognizer.SetInputToNull() }
                if ($null -eq $result) { Reply 'SILENCE' }
                else {
                    $confidence = $result.Confidence.ToString('0.000', [Globalization.CultureInfo]::InvariantCulture)
                    Reply ('HEARD|' + $confidence + '|' + (Encode $result.Text))
                }
            } elseif ($line.StartsWith('SPEAK|')) {
                $voice.Speak((Decode ($line.Substring(6))))
                Reply 'DONE'
            } else { throw 'Unknown command' }
        } catch { Reply ('ERR|' + (Encode $_.Exception.Message)) }
    }
} catch { Reply ('ERR|' + (Encode $_.Exception.Message)) }
finally {
    if ($recognizer) { $recognizer.Dispose() }
    if ($voice) { $voice.Dispose() }
}
