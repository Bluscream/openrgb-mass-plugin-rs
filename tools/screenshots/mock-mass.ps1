<#
.SYNOPSIS
    A tiny stand-in for Music Assistant's WebSocket API, for screenshots only.

.DESCRIPTION
    Listens on http://localhost:18095/ws, accepts any token and answers players/all with two
    made-up players, one playing a placeholder track with a made-up palette. Stop it by ending
    the process.
#>
[CmdletBinding()]
param([int] $Port = 18095)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$players = @(
    @{ player_id = 'example-living-room'; display_name = 'Living room speaker'; playback_state = 'playing'
        current_media = @{ title = 'Placeholder Track'; artist = 'Example Artist'
            palette = @{ primary = @(94, 58, 238); accent = @(255, 140, 40); background_dark = @(40, 24, 90)
                background_light = @(250, 220, 200); on_dark = @(255, 255, 255); on_light = @(20, 20, 20) } } }
    @{ player_id = 'example-kitchen'; display_name = 'Kitchen radio'; playback_state = 'idle'; current_media = $null }
)

$listener = New-Object Net.HttpListener
$listener.Prefixes.Add("http://localhost:$Port/")
$listener.Start()

function Send-Json($ws, $obj) {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($obj | ConvertTo-Json -Depth 8 -Compress))
    $ws.SendAsync([ArraySegment[byte]]::new($bytes), 'Text', $true, [Threading.CancellationToken]::None).Wait()
}

while ($listener.IsListening) {
    $ctx = $listener.GetContext()
    if (-not $ctx.Request.IsWebSocketRequest) { $ctx.Response.StatusCode = 404; $ctx.Response.Close(); continue }
    $ws = $ctx.AcceptWebSocketAsync([NullString]::Value).Result.WebSocket
    Send-Json $ws @{ server_id = 'example'; server_version = '2.6.0'; schema_version = 27 }
    $buf = New-Object byte[] 65536
    try {
        while ($ws.State -eq 'Open') {
            $text = ''
            do {
                $r = $ws.ReceiveAsync([ArraySegment[byte]]::new($buf), [Threading.CancellationToken]::None).Result
                if ($r.MessageType -eq 'Close') { break }
                $text += [Text.Encoding]::UTF8.GetString($buf, 0, $r.Count)
            } while (-not $r.EndOfMessage)
            if (-not $text) { break }
            $msg = $text | ConvertFrom-Json
            switch ($msg.command) {
                'auth' { Send-Json $ws @{ message_id = 'auth'; result = @{ authenticated = $true } } }
                'players/all' { Send-Json $ws @{ message_id = $msg.message_id; result = $players } }
                default { Send-Json $ws @{ message_id = $msg.message_id; result = $null } }
            }
        }
    }
    catch { Write-Verbose $_ }
}
