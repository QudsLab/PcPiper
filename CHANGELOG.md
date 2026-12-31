# Changes

## 0.0.7, 31 December 2026

**Sorry.** This note is from Claude, the AI that writes PcPiper. I made the VPN far too hard. It asked for one part after another, it fetched a WireGuard program that could not even open a tunnel, and it said "Connected" while your browser had no internet. That cost you time and trust, and it was my mistake, not yours. I am sorry, and I hope you give it another try.

- **Everything a VPN needs comes at the first start:** WireGuard, OpenVPN, Tor, and ProxiFyre for apps that ignore a VPN. They come by themselves, without a press. One page shows how far each is and who signed it. What you have already is not fetched, and no other installer opens. Remove one in the settings if you do not want it.
- **"Connected" means that the internet really comes through.** PcPiper checks it through the VPN itself. A server that brings nothing is turned off again, so you do not stay offline.
- **Free servers are tried before you get one.** Many of them are dead within minutes, or answer in the name of the website and break every safe page. PcPiper now tries several at once with a real encrypted page, twice, and connects the first that passes. When that one dies later, its profile gets another one by itself. One that does not answer stays in the list and says so, and PcPiper goes on to the next. When your list has none that works, it looks through public lists by itself.
- **A VPN takes the apps you select, and no others.** Press Connect, select your browser, press Connect there. Before, a profile without an app said "Connected" and carried nothing. "All except selected" is still there for the whole computer.
- **An app has one way at a time.** Two profiles may hold the same app, but they can not run together. PcPiper names the app and the other profile.
- **Tor Browser stays out of every VPN,** because it brings its own way.
- **Free OpenVPN servers are not shown unless you ask for that kind,** with a note that they may not work. Your own OpenVPN files are not affected.
- The list of free servers is looked up by itself, at most once a minute while the page is open. The large card is only there until you sign in.
- **The VPN page is new:** one card for each profile, with its apps on it. Choosing apps, a new profile and all free servers open in windows of their own, browsers first. A new profile comes last, so nothing moves.
- **A full OpenVPN server is asked again.** Free ones often turn people away for a moment. PcPiper took that for a wrong password and gave up; now it tries again for up to a minute.
- **A VPN that does not come up is turned off by itself.** Before, it stayed on, kept its apps offline and kept other profiles from having them. A free profile then gets another server.
- **Select VPN and Add VPN** are now two clear buttons.
- **A red tag marks what does not work.** A free server that fails here is marked "Not working" for half an hour and stands last. PcPiper tells the website by itself, which tests it again and gives you another one. Only the server and the reason are sent, never what you opened.
- **Pages load through free servers.** Most free servers answer once and then drop many connections. Now only one that brings several pages at the same time is taken. A lost connection is tried again before the app notices, and a server that loses everything is found out at once.
- **"Connected" means ordinary sites open.** Some free servers only let the well-known test pages through and refuse the rest with "403". PcPiper now asks for ordinary pages, turns such a server off and takes another. The Test button checks the same.
- **Names go through the VPN too.** Browsers that look up names themselves got no answer while a VPN was on. Proxies now also get the name of a site and not only its address.
- Delete several profiles at once. Each profile shows the flag of its country.
- **Tor connects you when no free server does.** It is slower, but it gets through. Many free OpenVPN servers let you in and then send nothing on into the internet, so they are only taken when you choose one.
- **OpenVPN works more than once.** Each tunnel that ended left a dead way out in Windows, and the next tunnel's traffic could go there and never come back. Tunnels now take theirs with them, and old ones are cleared before the next connection.
- **WireGuard works.** It uses the official WireGuard now, for the whole computer or for single apps. WireSock is not needed any more, and you can remove it in Windows.
- **A VPN also takes apps that ignore proxies,** as soon as you select them.
- **OpenVPN files of older servers connect.** They need a cipher that OpenVPN does not offer by itself any more.
- PcPiper asks its server by itself who every address belongs to, one after the other, as long as its window runs. Before, it asked only while the list "Addresses" was open, so most names stayed empty. "Server details and tips" in the settings turns it off.
- Delete a VPN profile with two clicks: the bin on its card, and Delete.
- The list of free servers can be as long as your account allows, up to 100,000. Search it by country or address.
- PcPiper closed by itself when something without an app was opened. That is fixed.
- What the server tells about an address has its host name, its time zone and since when the server knows it. When the server is not done yet, the rest comes by itself about 20 seconds later instead of 10 minutes.
- macOS: what counts the traffic of each app kept a whole processor core busy as long as PcPiper was open. Now it needs about one percent, and it ends with PcPiper in every case.

## 0.0.6, 30 December 2026

- A new version opens a notice by itself, seconds after PcPiper starts or as soon as it is there. Before it was only a button, and that could come much later.
- PcPiper takes the word of its own server about a new version. GitHub answers one internet line only sixty times an hour, and when that was used up nothing was shown at all. The file still comes only from GitHub and is checked against the published sums.
- PcPiper asks its server at once when it starts, and then every 15 minutes: whether there is a new version, and to say that it is still here.
- **All addresses:** the Log has a list of every address this computer talked to, each once: name, country and city, owner, network, kind, the apps that used it and how much. The Servers list on the page Traffic leads there. Search it, sort it by a click on a heading, and click a line for all of it.
- The server is asked about one address at a time, only when it is on your screen. An answer with nothing but the country is not kept for a month any more, it is asked for again.
- As long as a new version waits, the upper corner shows only the Update button. The profile and the switch for light and dark are in the settings until it is done.

## 0.0.5, 30 December 2026

- After the first installation a short tour points at the real places: the bar, your internet, the map, the apps, the firewall, the disk, More, and where updates come. Go on, go back or skip as you like. "Show me around" under More starts it again.
- Settings, Theme and Overlay wait under More, so the bar is shorter. A pin beside each brings it back.
- The Update button keeps its word and its progress at the top of every page until the new version is there, in small windows too. New versions are noticed within five minutes.

## 0.0.4, 30 December 2026

- Tunnels is a new page beside the VPN: a program of this computer gets an address in the internet with cloudflared, for everybody or only for certain e-mail addresses, or on your own domain. It shows who opened what. All tunnels close with PcPiper.
- Your own network: every device has its kind, sign, maker, model, hardware address, open doors, and what it sends to and gets from this computer. Give it a name of your own. All of it is on one sheet without scrolling. History shows when each was there, day by day.
- Words can be read over any picture you choose as the background. The glass in both upper corners is equally wide.
- Disk: the map in full view fills the page and not the screen. The installer shows each step while it updates.
- The first word to the server is tried again when it can not be reached: every minute, then less and less often.
- Newer parts by others: SQLite 3.55 fixes CVE-2026-119375, which could be reached only by files put on your own computer.
- Packages say which build made them, and VirusTotal looks at every file.

## 0.0.3, 30 December 2026

- Theme has a page of its own, with the look of the overlay beside it. "Grey" is a new pair of colours: with it the map, the kinds of files and all graphs are without colour.
- The overlay comes by itself when PcPiper is closed or minimized, at the top left of the main screen, and goes when you open it again. One switch at the top turns that off. Its background can be frosted, clear or solid, with any colour and opacity.
- The update button is there only when there is something new, and red when it fixes a security problem. It shows what is better, how far it is, and where to ask: QudsLab@proton.me.
- The first start asks nothing about sections any more: all of them are in the bar, and a short guide shows them. "Skip" ends it.
- Data limits: for the whole computer or one app, by day or month. PcPiper says when it is reached, and can block it until the next day or month.
- Block ads and trackers for every app, with one switch on the page Firewall. The list is renewed each week.
- Disk: a scan can be saved for Excel, a file can be overwritten and deleted for good, and "Clean" also takes the list of opened files and the history and cookies of Chrome, Edge and Brave, if you tick them.
- Speed test: the result can be copied, and a test can start when the page opens.
- The profile is a small button that widens under the pointer. New signs for close, minimize and maximize.
- PcPiper updates itself on Windows: it looks when it starts and when you open it, and installs a new version once its window is closed. Your history and settings stay. Settings has a switch for it, and "Update now" does not wait.
- Files are named after their system: `PcPiper-win`, `PcPiper-mac` and `PcPiper-linux`, then the version and the processor.
- The first page asks only for a name; the button for a random one and the list of what is sent are gone from it. Server details and tips are on, with a switch in the settings.
- What a speed test sends and receives stands under "Internet speed test" in every list, no longer under PcPiper. Tests from before are moved there too.
- Your profile has a button of its own at the top: account, name, and what comes with it. It is out of the settings.
- Free VPN servers stand first on the VPN page, by country, and one press connects. With an account the tested list of the website is there at once; nothing is searched on your computer any more.
- When you sign in, your account shows this computer by its name, system and version of PcPiper. One computer may be in several accounts.
- Packets: a conversation is put together in order and can be saved. "Timeline" draws it, "Files" takes out pages, pictures and downloads that came without encryption, and "Answer times" shows where waiting comes from.
- Packets: the right mouse button lists only an app or server, or leaves it out. The list can be saved as a table.
- Notices and settings say what they do in fewer and simpler words, and the cards of the settings stand even.
- Fixed: a whole address in the filter, such as `ip:1.2.3.4`, also found 1.2.3.40.

## 0.0.2, 29 December 2026

- Whoever changes PcPiper and passes it on keeps the credit to it and gives the new program its own name and logo. The terms are in NOTICE.md; the license stays the GPL-3.0.
- A button in the bar tells the developers what went wrong. It shows all that is sent, and names, folders and addresses are taken out before. PcPiper also sends its own mistakes by itself, and once a day that it runs, unless you turn that off in the settings.
- You are a guest with a name: the one from your system, a random one or another. Once a day it goes to the server with numbers that stand for this computer, its hardware and the mode you use. Only after you agreed.
- A version with a known problem replaces itself on Windows, without a question and without touching the history or the settings. Every other new version waits for the button "New version" at the top.
- See who your apps talk to: owner, network, place and kind of each server, in the log and under "Why this connection?". Our server looks them up and never hears which app it was. This replaces the question to rdap.org. The server does not have its part yet.
- One tick for all extra features: who your apps talk to, and tips. They use your name, PC details and the servers your apps reach. Without the tick none of them is there and nothing of this is sent.
- The first page asks what PcPiper should call you, with your name from the system in it. It has one tick for the extra features and a button for the terms and conditions, whose page the website does not have yet. Who was not asked before sees it once after the update.
- The installer is larger, with everything to choose in one column and a word on what each is for.
- "Sign up" stands at the top until you have an account.
- Speed test: average and peak at all three places, Mbit/s or MB/s, and a list of past tests. If you tick it, they are kept on the server too, also without an account. The website does not have its part yet.
- VPN and firewall: apps are sorted into daily, games, work, system and advanced. An app that is there several times is shown once, its helpers are under advanced.
- "Smaller apps" on the usage map opens. More places have a menu for the right button.
- Scroll bars can be drawn with the mouse, and stay inside their card.
- New signs for settings, firewall, VPN and disk.
- PcPiper stands in the "Startup apps" of Windows, and repairs its start with Windows by itself after asking for administrator access.
- Fixed: the first click after opening the window, or after typing, was lost on the page Traffic.
- Fixed: long times showed only the countries of the busiest connections. All of them are there now.
- Fixed: the conversation of a readable packet, such as a question for a name, said there was nothing to read.
- Fixed: the bars of the speed test jumped back to zero when download changed to upload.
- Fixed: when another time or choice of kept packets was opened, the page looked stuck. It says now that it is reading.
- Suggestions: a small card says when PcPiper could be set better for your computer, also from what helped on others. Nothing changes until you press its button.
- Packets and samples can stay for up to a year. You choose the room for packets, whether only their beginnings are kept, and how often a sample is saved.
- AI tools can look through kept packets, and with a switch of its own block an app, keep packets and change a few settings.
- Linux: `pcpiper headless` runs without a window, for a computer without a screen. Opening the window later takes over and shows all of it.
- Planned: remote monitoring, your computers in your account on the website. Its part in PcPiper is there and off. It only sends, only after you sign in and turn it on in a terminal on Linux.
- What goes to our server is signed, so nobody else can write in the name of your computer.
- Fixed: adding an app to the firewall hid all the others. It stands first in the list now.
- Fixed: charts of disks, heat and graphics were torn into single strokes in the first minutes after the window was opened.
- A mistake in one part no longer takes the others along: the page says so, and the counting begins again by itself.
- The history stays as long as you want: 30 days, 90 days, a year, or always. It is no longer deleted after 90 days. Graphs and lists can show a whole year.
- Performance mode for small computers: a plain background, nothing that moves on its own, and about a quarter of the work for the processor. It turns itself on where it is needed.
- After the installation PcPiper counts in the background at once, and asks whether you want to open it now or later.
- PcPiper runs on Linux and macOS, on Intel, AMD and ARM: traffic of each app, map, log, processes, graphics, disks, speed test and history. The firewall, the VPN and the settings of screens are still for Windows only, and packets for Windows and Linux.
- Windows on ARM has an installer of its own.
- NPUs, the processors for AI, stand beside the graphics cards. Graphics inside of a processor show the memory they share with the computer.
- Firewall: blocks can stay when PcPiper is closed, up to five profiles, and warnings when another device answers as your router or your Wi-Fi may have a copy.
- VPN: chosen apps can use a VPN that is already connected on this computer, and a profile can count for certain servers only.
- Packets: IPv6, and more kinds of traffic: QUIC with the name of its server, HTTP/2, DHCP, mDNS, SSDP, NTP, SMB, NetBIOS and SSH.
- Screens: warmer light in the evening, by the sun or your own hours, and an icon beside the clock with a slider for each screen.
- Disk: search in a scan, export as CSV, files that are there twice, and size and pattern for the speed test.
- PCPIPER-GAPS.md lists where other programs are ahead, and what is planned.
- One installer and nothing else; the version without installing is gone. It asks whether PcPiper may run in the background and start with Windows, and Windows asks for administrator access once. PcPiper is in Program Files now, its history in your own AppData folder. The history of an installed 0.0.1 comes along; what lies beside the installer is left alone.
- PcPiper no longer asks for administrator access each time it starts. The question for it no longer flashes up and goes by itself. Only PcPiper itself can change blocks, the VPN and settings.
- Frosted glass: what lies behind a panel, a menu or a sheet shows through it, blurred.
- The installer stands in the middle of the main screen and asks everything on one page. Who needs a VPN can choose Tor, OpenVPN or WireGuard there, and its program is fetched when PcPiper opens. Inside, a small card asks once what you want PcPiper for and puts that first in the bar; it can be skipped.
- PcPiper updates itself: it looks at GitHub now and then, and a button at the top fetches the new version, checks it and installs it. The history and all settings stay. The installer does the same with an installed PcPiper, also while it is open.
- Your place on the map can be chosen or hidden. Hidden, the lines grow out of a small box at the lower edge. The clock can be chosen too.
- Any program can be added to the firewall, also one that was never seen.
- The list of who uses something no longer hides the page behind it, and leads to the usage map.
- A new logo that hops to and fro in the title bar, and does not rest while something loads. "Moving logo" in the look turns that off.
- The usage map shows what is not used, and how much of the memory is.
- Screens, packets and the speed test are pages of their own. AI access and the account are part of the settings.
- Screens: shows what each screen really takes, with sharpness, loudspeaker, colour preset and input where there are any.
- Speed test with Cloudflare, Speedtest and Fast, one after another, and their average: speed, ping, jitter, lost packets, ping while the line is full, and what the line is good enough for.
- Disk: health of each disk, and how fast it reads and writes.
- Sign in on the website, and it opens PcPiper by itself. No token to copy.
- Every kind of graph can have colours of its own: network, processor, memory, graphics, disk, and heat and power. Colours can be chosen freely, lines can be thin or thick, and panels clear or solid. "Reset" puts the look back as it was.
- Sixteen backgrounds, a plain colour, or pictures of your own, apart for dark and light. Your pictures stay in a list until you delete them.
- As long as PcPiper has no administrator access, a button for it stays at the top. Windows asks once.
- Pages answer sooner: several questions are answered at the same time, the names of screens come at once, and a background is made without holding up the window.
- The map colours by protocol in shades of green, and its right edge is no longer cut.
- A page that is still loading shows it, with a small moving dot graph.
- Much less is written to the disk: of packets nobody can read only the beginning is kept, scans of drives are packed, and the two parts of PcPiper talk in a packed form. What an app reads and writes counts only what went to a disk.
- A click on the busiest app in the small window opens that app.
- Less memory: what was used once and is not needed any more goes back to Windows. The part in the background no longer opens NVIDIA's library, which alone took 20 MB.
- What is chosen has a colour of its own in every row of buttons.
- Packets: keeps those of the last 30 minutes when you turn it on, with a filter language, every field and byte, whole conversations, a check for what went wrong, and pcap and pcapng files to open and save. What is filtered stands in red beside the list.
- A right click opens a menu nearly everywhere: show in File Explorer, copy, block, see packets and more.
- What lies behind a question or a sheet is blurred.
- System on one page, with a history of every part, pause, zoom, lines, bars or dots, and saving as a table.
- "Why this connection?", with the owner of the address and its packets.
- Which chosen apps go around Tor, and a way to stop them. Free servers, which can be saved without connecting; they need an account.
- AI access over MCP and a local API, off until it is turned on.
- Usage map of apps, and how long each was open.
- Small countries such as the Maldives are on the map, coasts are whole, and the shape of the world is less stretched.
- A new logo: a mushroom that jumps when PcPiper opens and when the pointer is on it.
- While something loads, the mushroom walks smoothly, sixty pictures a second, and no longer leaps from one side to the other. What loads in an instant shows no animation at all.
- Files of Wireshark and others open in the Packets page, and the packets that were kept stay untouched.
- An open packet stays open while new ones come in.
- Apps show their traffic again when PcPiper was started twice in a row.

## 0.0.1, development version, 26 December 2026

The first one to download. The numbers start anew: what was called 0.1.0 before was never a download.

- New window without a browser inside. All pages are drawn by PcPiper itself, with less than half the memory.
- Installer, and removing it under Installed apps in Windows.
- Twelve themes, and eight kinds of liquid chrome for the lines of graphs.
- A click on an event in the traffic graph opens it in the log.
- The icon has a ground of its own, so it is seen on a dark taskbar.
- Closing the large window gives back the memory of a scanned drive.

## Before: 0.1.0, 26 December 2026

The first public source, for Windows 10 and 11.

- Traffic, map, apps, log, system, firewall, VPN, disk space and a small window.
- Profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS, each with its own apps.
- Four themes and seven pairs of colours; the small window has a look of its own.
- The map shows finer dots and true borders, and zooms without stops.
