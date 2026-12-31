# Reborn ![Stars](https://img.shields.io/github/stars/realTristan/Reborn?color=brightgreen) ![Watchers](https://img.shields.io/github/watchers/realTristan/Reborn?label=Watchers)
![banner](https://github.com/realTristan/Reborn/assets/75189508/0be2cf20-d63d-425a-ac96-0b1907896b4d)

# About
Reborn is a secure gaming anti-cheat written in Rust and is the superior to Versa, my other anti-cheat developed in Python. With Reborn, you can easily detect cheaters, hwid/ip-spoofers, macro-users, and more.
Because Reborn is implemented entirely in Rust, you can expect fast, and reliable program connectivity.

# Program Preview
The program has two primary screens. The first is the registration screen. When a user registers with their username, they can no longer change it. Their username becomes bound to their hwid. This makes it much easier
to detect hwid spoofers who are most likely cheating. The second screen is for token input. As a tournament host, you can generate a token in your discord server, with the `/token create` discord command. This
makes it so that all data and screenshots get sent to that channel.
<div float="left">
<img src="https://user-images.githubusercontent.com/75189508/210023258-362d4ca1-9f21-4d33-b9a5-579b0796bc58.PNG" width="400" height="375">
<img src="https://user-images.githubusercontent.com/75189508/210025481-cddd53e1-99ae-4f29-a723-ac355593c81d.PNG" width="400" height="375">
</div>

While the anti-cheat is running, the program sends a list of your running programs, your hardware information and a screenshot to the channel of the token every minute. Nothing is sent before you press Start or after you press Stop. A copy of everything that's sent is saved to a zip file in the folder that the program was started from.

# Setup
You need the current stable version of [Rust](https://rustup.rs) (1.95 or newer). The program only works on Windows. The server and discord bot also work on Linux, which needs the OpenSSL headers (`apt install pkg-config libssl-dev`).

## 1. Create the .env files
Copy `.env.example` to `.env` in the main folder, `server` and `discord_bot`, then fill them in:
- `SUPER_SECRET_CODE`: a long random string. Use the same one in all three files.
- `DISCORD_TOKEN`: the token of your bot from the [discord developer portal](https://discord.com/developers/applications). Use the same one for the server and the discord bot.

Never commit a .env file.

## 2. Start the server
```
cd server
cargo run --release
```
This creates `database.sqlite` and listens on http://127.0.0.1:8080. To let other computers connect, put it behind a reverse proxy with HTTPS and set `API_URL` for the program and the discord bot.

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

The secret code stops people from using the api with a browser or a script, but someone with enough time can still get it out of the program. Don't use it for anything else.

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

# Discord Bot
The discord bot is used to create new vac tokens, delete tokens, and to get a token's information. Each of these functions can be called by the tournament host
in their corresponding discord server. By default, only members with the Manage Channels permission can use them. The tokens expire after 24 hours.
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

Every request needs these two headers. An access token works for 8 seconds, and can only be used once. If a request fails, the status is 400 and the `response` is the reason.
## Accounts
### Register with HWID
```go
HTTP PUT /account/register/
HEADERS: {
    authorization: SHA256("user hardware id"),
    access_token: SHA256("{authorization}:{time_in_seconds}:{secret_key}")
}
BODY: {
    username: "the username provided by the user, 3 to 16 letters and numbers",
    identifier: "user hardware id, the same as the authorization header"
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
    identifier: "user hardware id, the same as the authorization header"
}
RESPONSE: {
    status: 200/400,
    username: "the user's username"
}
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
