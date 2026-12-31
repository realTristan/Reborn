# Reborn ![Stars](https://img.shields.io/github/stars/realTristan/Reborn?color=brightgreen) ![Watchers](https://img.shields.io/github/watchers/realTristan/Reborn?label=Watchers)
![banner](https://github.com/realTristan/Reborn/assets/75189508/0be2cf20-d63d-425a-ac96-0b1907896b4d)

# About
Reborn is a gaming anti-cheat written in Rust and is the successor to Versa, my other anti-cheat developed in Python. The players of a tournament run it while they play, and the host gets the reports in a discord channel. It looks for macros, changed hardware ids, and hidden or changing ip addresses.

Reborn never bans or blocks anyone. It tells the tournament host what it found and why, and the host decides what to do with it.

# Program Preview
The first time you open it, you pick a username. It's bound to your hwid and can't be changed, which makes it easier to notice someone who changed their hwid to play with another account.

After that, you enter a token and press Start. The tournament host creates the token with `/token create` in their discord server, and all of the reports and screenshots get sent to the channel they used it in.
<p>
  <img src=".github/register.webp" width="260" alt="Registering with a username">
  <img src=".github/start.webp" width="260" alt="What gets sent, and where to enter the token">
  <img src=".github/running.webp" width="260" alt="Running, with a log of every report">
</p>

# What it checks and sends
Nothing is watched or sent before you press Start or after you press Stop, other than the login. The program doesn't start by itself, doesn't hide, and doesn't touch other programs. It doesn't need to be started as an administrator.

When you log in, register or press Start, the program sends hashes of the hardware ids of your computer.

While it's running, the host gets these every minute:
- Your running programs, hardware information and a screenshot of your main monitor
- How many times you clicked and pressed keys, how many a program sent, and the fastest speed. **Which keys you press, what you type and where your mouse is are never saved or sent.** The program only uses them to know if two presses are from the same key
- The findings of the checks below

When you press Stop, the host gets one last message with the counts and findings from before that.

A copy of every report and all of the findings is saved to a zip file in the folder that the program was started from. If the connection is lost, the program keeps the last 10 reports and sends them when the server is back. The zip file always has all of them, even if the computer was turned off while playing.

## Findings
Every finding has a reason, and one of these:
- `info`: common on normal computers, but useful to know
- `suspicious`: unusual, and worth asking the player about
- `likely`: can't really be explained by normal use

| What | How |
| --- | --- |
| Macros and auto clickers | The same button is pressed 25 times a second or more for 5 seconds, with almost exactly the same time between 50 presses, or with the same pauses over and over again. Holding down a key and worn out mice that press twice don't count |
| Input from a program | Windows says that a program sent the clicks instead of a mouse. For key presses this is only `info`, because software that remaps keys does it too |
| Macro programs | A well-known auto clicker or macro program is running |
| Changed hardware ids | Windows and the BIOS return a different serial number, or the address of a network card was changed. The server also compares the motherboard, BIOS, disk, Windows installation and network card with the last time. One new part is a normal upgrade, three or more are suspicious |
| The same computer | Three or more parts are the same as the ones of another account |
| Hidden or changing ip address | A VPN is on, the ip address changes while playing, or other players are using the same one. The last one is only `info`, because it's normal at home, at school or at a LAN |

The limits were picked so that they miss some macros instead of accusing someone who plays normally.

## Limits
- Reborn is a normal program, so someone with enough time can change it or block its checks. It makes cheating harder, but it can't stop everyone
- It doesn't look inside of the game, so it can't find an aimbot or a wallhack. Use the screenshots and running programs for that
- Macros with random delays look like a person if they run inside of the mouse itself. The same is true for slow macros
- The programs are found by their name, which can be changed
- Remote desktop and controller software also send their clicks from a program
- An ip address can't be faked, only hidden behind a VPN or proxy. The server doesn't use a list of VPN addresses, so it only knows about a VPN if the program can see it

# Privacy
The program only sends hashes of your hardware ids, never the ids themselves. Your account is bound to the hash of your hwid. The server hashes the other hardware ids and your ip address with a secret key that only it has, and saves the result. The addresses are deleted after a day. The reports aren't saved on the server, they are only sent to the discord channel of the token.

# Setup
You need the current stable version of [Rust](https://rustup.rs) (1.95 or newer). The program only works on Windows. The server and discord bot also work on Linux, which needs the OpenSSL headers (`apt install pkg-config libssl-dev`). They should work on macOS too, but I haven't tried it.

## 1. Create the .env files
Copy `.env.example` to `.env` in the main folder, `server` and `discord_bot`, then fill them in:
- `SUPER_SECRET_CODE`: a long random string. Use the same one for the program and the server.
- `DISCORD_TOKEN`: the token of your bot from the [discord developer portal](https://discord.com/developers/applications). Use the same one for the server and the discord bot.

Never commit a .env file.

## 2. Start the server
```
cd server
cargo run --release
```
This creates `database.sqlite` and listens on http://127.0.0.1:8080. It also creates `hash.key`, the secret key for the hashes. Never share it, and keep it together with your backups of the database. If it's lost the accounts still work, but the hardware ids have to be saved again.

To let other computers connect, put it behind a reverse proxy with HTTPS and set `API_URL` for the program and the discord bot. Set `TRUSTED_PROXIES` in `server/.env` to the ip address of the proxy (`127.0.0.1` if it's on the same computer), and make sure that it sends the `X-Forwarded-For` header. Without this, the server skips the checks and limits for ip addresses.

The reports have a screenshot in them, so the proxy has to allow requests of 16 MB. The limit of nginx is only 1 MB by default, which can be changed with `client_max_body_size 16m;`.

## 3. Start the discord bot
Invite the bot to your server with the `bot` and `applications.commands` scopes, and the Send Messages, Embed Links and Attach Files permissions. Then start it:
```
cd discord_bot
cargo run --release
```

## 4. Start the program
From the main folder:
```
cargo run --release
```
To make a program that you can give to other people, set `SUPER_SECRET_CODE` and `API_URL` as environment variables before you run `cargo build --release`. They will be built into `target/release/reborn_program.exe`.

The secret code stops people from using the api with a browser or a script, but someone with enough time can still get it out of the program. Don't use it for anything else. It can't be used to create tokens, because only the discord bot can do that.

## 5. Put it online
1. Pick a new `SUPER_SECRET_CODE`, and build the server, the discord bot and the program from the same commit. Older ones don't work with each other.
2. Update the server and the discord bot at the same time. Delete an old `database.sqlite` first, the server only opens databases that this version created.
3. Set `TRUSTED_PROXIES` in `server/.env`, and `client_max_body_size 16m;` if you use nginx. [Start the server](#2-start-the-server) explains both.
4. Back up `server/hash.key` together with `server/database.sqlite`.
5. Give the new program to your players.

## Tests
Each folder has its own tests. From the main folder (use Git Bash on Windows):
```
cargo test && (cd server && cargo test) && (cd discord_bot && cargo test)
```
The code style is checked with rustfmt and clippy. Run these in each folder:
```
cargo fmt
cargo clippy --all-targets
```
The tests also simulate people who click in different ways, to check that the macro detection doesn't accuse them. To try more of them:
```
SIMULATED_SESSIONS=5000 cargo test --release players -- --nocapture
```

# Discord Bot
The discord bot is used to create new vac tokens, delete tokens, and to get a token's information. Each of these functions can be called by the tournament host
in their corresponding discord server. By default, only members with the Manage Channels permission can use them. The tokens expire after 24 hours.

Discord accepts around one message a second in a channel, and every player sends one a minute. With more than 40 players, create tokens in more than one channel.
## Create a Token
```go
/token create
```

## Delete a Token
```go
/token delete {token}
```

## Get Token Info
```go
/token info {token}
```

# API Documentation
For clarity regarding how the program, discord bot, and server backend work, I wrote a quick api documentation to explain the functionalities behind the scenes.

Every request needs these two headers. An access token works for 8 seconds, and can only be used once. If a request fails, the `response` is the reason:
- `400`: something is wrong with the request
- `429`: more than 60 requests in a minute, or too many accounts from one ip address
- `500`: something is wrong with the server
- `502`: discord isn't available, so try again later

For the accounts, sessions and messages the `secret_key` is the `SUPER_SECRET_CODE`. For the tokens it's `SHA256("reborn:bot:{DISCORD_TOKEN}")`, which only the server and the discord bot know.
## Accounts
### Register with HWID
```go
HTTP PUT /account/register/
HEADERS: {
    authorization: SHA256("user hardware id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
BODY: {
    username: "the username provided by the user, 3 to 16 letters and numbers. The letter case doesn't make it a different name",
    identifier: "user hardware id, the same as the authorization header",
    hardware: "optional, the hashes of the parts (see below)"
}
RESPONSE: {
    status: 200/400
}
```

### Login with HWID
```go
HTTP POST /account/login/
HEADERS: {
    authorization: SHA256("user hardware id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
BODY: {
    identifier: "user hardware id, the same as the authorization header",
    hardware: "optional, the hashes of the parts (see below)"
}
RESPONSE: {
    status: 200/400,
    username: "the user's username"
}
```

### Hardware
The server compares these with the last time. Parts that can't be read are left out.
```go
{
    board: SHA256("reborn:board:{motherboard serial number}"),
    bios: SHA256("reborn:bios:{BIOS serial number}"),
    disk: SHA256("reborn:disk:{disk serial number}"),
    windows: SHA256("reborn:windows:{id of the Windows installation}"),
    network: SHA256("reborn:network:{address of the network card}")
}
```

## Sessions
Both of these also send a discord message, so the body and response are the same as for Send Embed below. The body of the start can have the `hardware` too.
### Start
```go
HTTP PUT /session/{token}/
```

### Stop
```go
HTTP POST /session/{token}/stop/
```

## Discord Messages
### Send Embed
```go
HTTP POST /message/{token}/
URL_PARAMETERS: {
    token: "a token that was generated for the channel"
}
HEADERS: {
    authorization: SHA256("user hardware id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
BODY: {
    content: "text of the message",
    embeds: [discord embeds],
    attachments: [{name: "file name", url: "data:{type};base64,{data}"}]
}
RESPONSE: {
    status: 200/400/502,
    findings: [{code: "what was found", severity: "info/suspicious", reason: "why"}]
}
```

## Tokens
### Generate New Token
```go
HTTP PUT /token
HEADERS: {
    authorization: SHA256("discord user id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
BODY: {
    channel: "regular channel id as int"
}
RESPONSE: {
    status: 200/400,
    token: "generated token"
}
```

### Delete Token
Only the user who created the token can delete it.
```go
HTTP DELETE /token/{token}
HEADERS: {
    authorization: SHA256("discord user id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
```

### Get Token Data
```go
HTTP GET /token/{token}
HEADERS: {
    authorization: SHA256("discord user id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
RESPONSE: {
    status: 200/400,
    token: "token",
    channel: "channel id",
    created_by: "who created the token",
    created_at: "when the token was created",
    expires_in: "how many milliseconds until the token expires"
}
```

# License
MIT License

Copyright (c) 2022 Tristan

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
