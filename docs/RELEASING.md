# Release a version

How a signed setup and its `latest.json` are made, checked and put on GitHub. Publishing is the owner's decision, each time. Nothing here publishes by itself.

Players' Playprint asks one address: `releases/latest/download/latest.json` of this repository. It holds the version, a few notes, the address of the setup and its signature. As soon as a release is the "latest" one on GitHub, every Playprint may offer it.

## The signing key

Updates are signed with a free key of our own, not with a Windows certificate: SmartScreen may still warn about a setup downloaded by hand.

- The public key is in `src-tauri/tauri.conf.json`. Every installed Playprint has it and refuses anything else.
- The private key and its password are in the project's secrets folder, outside every copy of the repository. Nobody pastes them in a terminal, a chat, a commit or a report.
- An ordinary build and `npm run check` need neither.

**Keep two copies of that folder, one of them away from this PC.** If the key or its password is lost, no installed Playprint can be updated from the app any more: a new key means a new setup that each player downloads and installs by hand, once. Their hours stay. If someone else gets the key, do the same, and say so on the releases page: until a player installs that setup, their Playprint trusts the old key.

## Make it

1. On `main`, with the owner's go: the version is the same in `Cargo.toml` and `package.json`, higher than the last one, three plain numbers such as `0.5.0`. A version such as `0.5.0-beta.1` is never offered.
2. `npm run check` passes.
3. Write the notes in a text file outside the repository, in French, for a player: one thing per line, six lines at most, 160 characters each. Playprint shows them as plain text.
4. Build:

   ```powershell
   $env:PLAYPRINT_SECRETS = "<the project's secrets folder>"
   npm run app:release -- "<the file of notes>"
   ```

   It gives the key to the build by its path, for that command alone, and writes two files in `target/release/publish`: the setup and `latest.json`.

## Check it

The command above refuses to end if one of these is wrong. `npm run app:release -- "<the file of notes>" --no-build` checks again without building:

- the version is a plain one, the same in the setup, its signature and `latest.json`;
- the setup matches its signature, with the public key of the repository;
- the address is the one the release will have;
- the notes fit in the app;
- the program inside the setup holds the address of the releases, and not the local one of the tests;
- nothing in the setup tells who built it: neither the Windows user name, nor the user profile, nor the folder of the project, in 8 or 16 bits. The setup is unpacked for that, and only counts are shown. `trim-paths` in `Cargo.toml` keeps them out.

Any other setup meant to be shared goes through the same search: `npm run setup:check -- "<the setup>"`.

What it cannot check: install the setup over the previous version on a PC, by hand, before publishing.

## Put it on GitHub

1. Create a **draft** release with the tag `v<version>` (the `v` counts: it is in the address), from the commit that was built.
2. Attach both files of `target/release/publish`, without renaming them.
3. Do not tick "pre-release": GitHub would not make it the latest one.
4. Publish. A release without `latest.json` stops every update until the next one: Playprint then says that GitHub does not give the new version.
5. Open `https://github.com/raphaelpernel/playprint/releases/latest/download/latest.json`: it must show the new version. Then click "Vérifier maintenant" in an older Playprint.

## When a setup is interrupted

- **The setup dies before it does anything, or is never ready:** Playprint has not closed and went on tracking. It ends the setup after a minute at most, says so and goes on. The setup writes nothing until Playprint authorizes it.
- **The setup is killed by force right after Playprint closed:** nothing opens Playprint again. The old program is still whole: the player opens it, and the new version is offered again.
- **The setup fails or is closed later:** the old program takes its place again and Playprint opens. If it cannot be put back, nothing is run, a message says to install Playprint again, and the old program stays beside, as `playprint.exe.old`.
- **The power goes out during the second when the program is written:** nothing runs afterwards to repair it, and Playprint may no longer open. The player downloads the setup from the releases page and runs it again, choosing "Ne pas désinstaller". Their hours are elsewhere and untouched, and Playprint also copied them just before. Say it like that to whoever asks.

A replacement that a power cut cannot break needs the new program to be written beside the old one, then to take its name in one step. Tauri's setup template does not work like that: see "Left for the installer" in the plan of lot 4B.

## Take it back

Delete the release, or publish a higher version. Playprint never goes back to an older one, so whoever already updated only gets a higher number.

## Players who have a version without updates

Playprint 0.3.0 and earlier cannot update themselves. They install the first version that can by hand, once: quit Playprint, run the setup, choose "Ne pas désinstaller".

## Try an update without publishing

`docs/lot-4b-verification.md`, in French: two setups of the test identity, a key made for the occasion and a server on the PC.

The owner starts there, in about three minutes: `npm run update:build` on a clean commit, `npm run pass:tools`, then `npm run update:try`. It prepares everything, says what to click and what must be seen, compares by itself, and tidies up at the end or on Ctrl+C. It never clicks. It ends with "Réussi", "Raté" or "Pas concluant": publish after the first one only. `npm run update:try -- -Check` lists what is against it and writes nothing.

- It asks nothing of the Internet: the test setups never install WebView, and the server is on this PC.
- `.validation/update-try` holds the setups, `essai.json` (their commit and the SHA-256 of each file) and the scripts Tauri generated for them, `9.0.0.nsi` and `9.1.0.nsi`. The try refuses them if a byte or the commit is another one.
- If its terminal was closed in the middle, `npm run pass -- -Clean` removes what is left, captures included.
