//! Los signos de VEIL: un dibujo propio para cada clase de aplicación. No son logotipos: un
//! navegador es un globo y un correo es un sobre, sea de quien sea.
//!
//! Cada signo es una lista de trazos en un cuadrado de 100, separados por `|`:
//! `f` rellena, `h` rellena a media tinta, `x` borra; con un número detrás repasan con ese grosor.
//! Las formas son `M L C Z` como en un SVG, `O x y rx ry` un óvalo y `R x y ancho alto radio` un
//! rectángulo redondeado.
use crate::{
    draw::{Canvas, Fill, Track},
    theme::alpha,
};

/// Identificador, nombre y dibujo.
pub const SIGNS: [(&str, &str, &str); 26] = [
    ("navegador", "Navegador", "f7 O 50 50 38 38|f6 O 50 50 17 38|f6 M 14 38 L 86 38|f6 M 14 62 L 86 62"),
    ("carpeta", "Carpeta", "h M 10 30 C 10 22 14 18 22 18 L 38 18 C 43 18 45 20 48 24 L 51 28 L 78 28 C 86 28 90 32 90 40 L 90 60 L 10 60 Z|x R 6 37 88 60 12|f R 10 41 80 42 10"),
    ("musica", "Música", "f8 M 38 72 L 38 24 L 80 15 L 80 63|f M 34 20 L 84 9 L 84 29 L 34 40 Z|f O 27 74 15 12|f O 69 65 15 12"),
    ("correo", "Correo", "f R 9 20 82 60 12|x7 M 14 30 L 44 53 C 48 56 52 56 56 53 L 86 30"),
    ("chat", "Chat", "f M 50 12 C 74 12 92 27 92 47 C 92 67 74 82 50 82 C 44 82 39 81 34 80 C 28 85 21 89 13 90 C 17 85 19 79 19 73 C 12 66 8 57 8 47 C 8 27 26 12 50 12 Z|x O 31 47 6 6|x O 50 47 6 6|x O 69 47 6 6"),
    ("codigo", "Código", "f9 M 30 28 L 9 50 L 30 72|f9 M 70 28 L 91 50 L 70 72|h8 M 57 20 L 43 80"),
    ("terminal", "Terminal", "f10 M 16 24 L 42 49 L 16 74|h10 M 50 76 L 86 76"),
    ("ajustes", "Ajustes", "f G 50 50 41 31 8|x O 50 50 15 15"),
    ("fotos", "Fotos", "f R 9 16 82 68 13|x O 31 38 8 8|x M 9 78 L 34 54 C 37 51 40 51 43 54 L 53 64 L 65 50 C 68 47 71 47 74 50 L 91 68 L 91 78 C 91 80 90 84 78 84 L 22 84 C 11 84 9 80 9 78 Z|h M 15 76 L 36 57 C 37 56 39 56 41 57 L 60 77 Z|h M 66 77 L 57 68 L 67 56 C 69 54 71 54 73 56 L 85 69 C 85 74 82 77 78 77 Z"),
    ("video", "Video", "f R 9 17 82 66 14|x M 41 35 C 41 32 44 30 47 32 L 68 46 C 71 48 71 52 68 54 L 47 68 C 44 70 41 68 41 65 Z"),
    ("juegos", "Juegos", "f M 30 26 L 70 26 C 83 26 88 36 91 51 C 94 66 93 78 84 80 C 75 82 72 70 66 66 L 34 66 C 28 70 25 82 16 80 C 7 78 6 66 9 51 C 12 36 17 26 30 26 Z|x6 M 33 37 L 33 55|x6 M 24 46 L 42 46|x O 66 52 5 5|x O 75 41 5 5"),
    ("documento", "Documento", "f M 30 9 L 56 9 L 82 35 L 82 80 C 82 87 78 91 71 91 L 30 91 C 23 91 19 87 19 80 L 19 20 C 19 13 23 9 30 9 Z|x M 55 6 L 88 39 L 60 39 C 56 39 53 36 53 32 L 53 6 Z|h M 59 13 L 78 32 L 62 32 C 60 32 59 31 59 29 Z|x6 M 33 54 L 67 54|x6 M 33 70 L 57 70"),
    ("hoja", "Hoja de cálculo", "f R 12 13 76 74 12|x5 M 12 38 L 88 38|x5 M 12 62 L 88 62|x5 M 39 38 L 39 90"),
    ("calendario", "Calendario", "f M 25 18 L 75 18 C 84 18 88 22 88 31 L 88 37 L 12 37 L 12 31 C 12 22 16 18 25 18 Z|h M 12 43 L 88 43 L 88 75 C 88 84 84 88 75 88 L 25 88 C 16 88 12 84 12 75 Z|f7 M 33 10 L 33 22|f7 M 67 10 L 67 22|f O 33 57 6 6|f O 50 57 6 6|f O 67 57 6 6|f O 33 74 6 6|f O 50 74 6 6"),
    ("notas", "Notas", "h M 26 14 L 74 14 C 82 14 86 18 86 26 L 86 74 C 86 82 82 86 74 86 L 26 86 C 18 86 14 82 14 74 L 14 26 C 14 18 18 14 26 14 Z|x M 24 76 L 30 52 L 74 6 L 98 28 L 53 72 Z|f M 36 55 L 71 18 C 74 15 78 15 81 18 L 84 21 C 87 24 87 28 84 31 L 49 66 L 32 70 Z"),
    ("tienda", "Tienda", "f M 19 32 L 81 32 L 87 78 C 88 86 84 90 77 90 L 23 90 C 16 90 12 86 13 78 Z|f7 M 33 36 L 33 27 C 33 5 67 5 67 27 L 67 36|x6 M 34 47 C 35 67 65 67 66 47"),
    ("camara", "Cámara", "f M 36 17 L 64 17 C 68 17 70 19 72 22 L 76 28 L 80 28 C 88 28 92 32 92 40 L 92 71 C 92 79 88 83 80 83 L 20 83 C 12 83 8 79 8 71 L 8 40 C 8 32 12 28 20 28 L 24 28 L 28 22 C 30 19 32 17 36 17 Z|x O 50 54 20 20|f O 50 54 13 13|x O 79 40 4 4"),
    ("calculadora", "Calculadora", "f R 17 9 66 82 13|x R 28 20 44 17 5|x O 33 51 5 5|x O 50 51 5 5|x O 67 51 5 5|x O 33 65 5 5|x O 50 65 5 5|x O 33 79 5 5|x O 50 79 5 5|x R 62 60 10 24 5"),
    ("diseno", "Diseño", "f M 50 10 C 75 10 92 26 92 46 C 92 60 83 66 72 66 L 63 66 C 56 66 54 72 57 77 C 61 84 58 90 50 90 C 27 90 8 73 8 50 C 8 27 27 10 50 10 Z|x O 28 48 6.5 6.5|x O 38 29 6.5 6.5|x O 60 27 6.5 6.5|x O 76 42 6.5 6.5"),
    ("nube", "Nube", "f M 29 78 C 16 78 7 69 7 57 C 7 46 15 38 26 37 C 30 25 40 18 52 18 C 67 18 78 28 80 42 C 88 44 93 51 93 60 C 93 70 85 78 75 78 Z"),
    ("equipo", "Equipo", "f R 8 15 84 56 11|x4 M 15 52 L 32 52 L 41 31 L 54 60 L 62 44 L 67 52 L 85 52|h M 41 71 L 59 71 L 62 82 L 38 82 Z|f6 M 31 85 L 69 85"),
    ("reloj", "Reloj", "f O 50 50 41 41|x7 M 50 25 L 50 51 L 67 61"),
    ("mapa", "Mapa", "f M 50 92 C 41 78 20 60 20 39 C 20 21 33 9 50 9 C 67 9 80 21 80 39 C 80 60 59 78 50 92 Z|x O 50 39 13 13"),
    ("clave", "Clave", "f R 18 42 64 48 13|f9 M 32 44 L 32 32 C 32 8 68 8 68 32 L 68 44|x O 50 62 7 7|x7 M 50 64 L 50 74"),
    ("descarga", "Descarga", "f10 M 50 13 L 50 57|f10 M 30 40 L 50 59 L 70 40|h10 M 16 68 L 16 76 C 16 83 20 86 26 86 L 74 86 C 80 86 84 83 84 76 L 84 68"),
    ("ia", "Asistente", "f M 45 14 C 49 39 59 49 84 53 C 59 57 49 67 45 92 C 41 67 31 57 6 53 C 31 49 41 39 45 14 Z|h M 79 8 C 81 19 84 22 95 24 C 84 26 81 29 79 40 C 77 29 74 26 63 24 C 74 22 77 19 79 8 Z"),
];
/// Con qué se reconoce cada clase. `=` pide el nombre entero; lo demás alcanza con que aparezca.
/// La primera que coincide gana: van primero las más precisas.
const KNOWN: [(&str, &str); 26] = [
    ("clave", "bitwarden|1password|keepass|lastpass|authenticator|protonpass|dashlane|windowsdefender|securityhealth|seguridad de windows|windows security|protonvpn|nordvpn|=vpn|wireguard|openvpn"),
    ("ia", "chatgpt|claude|copilot|gemini|perplexity|ollama|lm studio|lmstudio"),
    ("codigo", "visual studio|=code|=code - insiders|vscodium|=codium|devenv|cursor|windsurf|=zed|sublime|notepad++|intellij|=idea64|pycharm|webstorm|phpstorm|rider64|clion|goland|rustrover|androidstudio|android studio|=studio64|eclipse|=atom|neovim|=nvim-qt|=gvim|github desktop|githubdesktop|gitkraken|sourcetree|postman|insomnia|docker|dbeaver|ssms|datagrip"),
    ("terminal", "windowsterminal|windows terminal|=terminal|=wt|=cmd|command prompt|símbolo del sistema|simbolo del sistema|powershell|=pwsh|alacritty|wezterm|=hyper|tabby|putty|git bash|=git-bash|=wsl|ubuntu|warp terminal|=warp|conemu|mintty|kitty"),
    ("hoja", "excel|libreoffice calc|=scalc|google sheets|hojas de cálculo|hojas de calculo|numbers"),
    ("calculadora", "calculator|calculadora|=calc|speedcrunch"),
    ("calendario", "outlookcalendar|calendar"),
    ("correo", "outlook|thunderbird|windowscommunicationsapps|=mail|=correo|gmail|protonmail|proton mail|mailbird|=em client|=mailclient|=hxoutlook|spark mail|betterbird"),
    ("navegador", "chrome|msedge|microsoft edge|microsoftedge|=edge|firefox|brave|opera|vivaldi|chromium|=arc|zen browser|=zen|librewolf|waterfox|=tor browser|duckduckgo|iexplore|internet explorer|floorp|thorium"),
    ("carpeta", "windows.explorer|=explorer|file explorer|explorador de archivos|totalcmd|total commander|doublecmd|=files|filesapp|directory opus|=dopus|7zfm|7-zip|winrar|winzip|peazip|freecommander|=onecommander|everything"),
    ("ajustes", "immersivecontrolpanel|systemsettings|=settings|=configuración|=configuracion|control panel|panel de control|=control|powertoys|nvidia app|nvidia control|radeon software|realtek audio|logi options|=lghub|icue|synapse|armoury|easy tune"),
    ("musica", "spotify|zunemusic|itunes|apple music|applemusic|amazon music|tidal|deezer|foobar|winamp|musicbee|youtube music|audacity|ableton|fl studio|=fl64|reaper|bandlab|soundcloud|aimp|voicemeeter|=media player|reproductor multimedia"),
    ("video", "=vlc|vlc media|mpc-hc|=mpv|potplayer|netflix|primevideo|prime video|disney|=hbo max|=max|youtube|twitch|plex|kodi|zunevideo|premiere|davinci|resolve|capcut|clipchamp|obs studio|=obs64|=obs|camtasia|handbrake|stremio|jellyfin|after effects|=afterfx"),
    ("chat", "whatsapp|telegram|discord|slack|teams|=signal|messenger|skype|=zoom|zoom.us|element|mattermost|viber|wechat|weixin|=line|google chat|webex|google meet|instagram|threads"),
    ("tienda", "windowsstore|microsoft store|=winstore.app|=tienda|amazon|mercado libre|mercadolibre|=store|aliexpress|ebay"),
    ("camara", "windowscamera|=camera|=cámara|=camara|screensketch|snippingtool|snipping tool|=recortes|herramienta recortes|sharex|greenshot|lightshot|flameshot"),
    ("fotos", "windows.photos|=photos|=fotos|irfanview|faststone|google photos|=xnview|xnviewmp|imageglass|lightroom|darktable|rawtherapee|=nomacs|pinterest"),
    ("diseno", "figma|photoshop|illustrator|indesign|=paint|mspaint|microsoft.paint|paint.net|paintdotnet|=gimp|gimp-|krita|inkscape|blender|canva|coreldraw|=affinity|affinity |aseprite|sketchup|=xd|adobe xd|clip studio|clipstudio|procreate|autocad|fusion 360|penpot"),
    ("juegos", "steam|epicgames|epic games|=gog galaxy|galaxyclient|xbox|gamingapp|=origin|ea app|=eadesktop|ubisoft|uplay|battle.net|riot client|riotclient|league of legends|valorant|minecraft|roblox|playnite|itch|geforce now|heroic|rockstar|retroarch|dolphin-emu|solitaire|solitario"),
    ("notas", "notepad|bloc de notas|obsidian|notion|onenote|stickynotes|sticky notes|notas rápidas|notas rapidas|evernote|joplin|logseq|=todo|to do|=todos|todoist|trello|google keep|=keep|simplenote|typora|anytype|craft docs"),
    ("documento", "winword|=word|microsoft word|acrobat|=acrord32|sumatrapdf|foxit|=pdf|libreoffice|soffice|=swriter|powerpnt|powerpoint|google docs|google slides|kindle|calibre|okular|wordpad|onlyoffice|=wps|zotero|mendeley"),
    ("nube", "onedrive|dropbox|google drive|=googledrivefs|megasync|=mega|nextcloud|icloud|pcloud|=box|=weather|bingweather|=clima|=tiempo|nvidia broadcast"),
    ("reloj", "windowsalarms|=clock|=reloj|toggl|clockify|alarmas y reloj"),
    ("mapa", "windowsmaps|=maps|=mapas|google maps|google earth|googleearth|=waze"),
    ("descarga", "qbittorrent|utorrent|bittorrent|transmission|=deluge|jdownloader|free download manager|=fdm|=idman|internet download manager|motrix|=setup|installer"),
    ("equipo", "taskmgr|task manager|administrador de tareas|virtualbox|vmware|=vmconnect|hyper-v|=mstsc|remote desktop|escritorio remoto|anydesk|teamviewer|rustdesk|parsec|cpu-z|=cpuz|hwinfo|hwmonitor|msi afterburner|msiafterburner|=mmc|=perfmon|=resmon|crystaldisk|procexp|parallels|moonlight"),
];
pub fn drawing(id: &str) -> Option<&'static str> {
    SIGNS.iter().find(|s| s.0 == id).map(|s| s.2)
}
/// El nombre con el que Windows conoce a una aplicación, sin carpetas ni extensión.
fn plain(path: &str) -> String {
    let path = path.to_lowercase();
    let last = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    for end in [".exe", ".lnk", ".appref-ms", ".url", ".bat", ".cmd"] {
        if let Some(stem) = last.strip_suffix(end) {
            return stem.trim().into();
        }
    }
    // De una aplicación de la Tienda alcanza con el paquete: lo que sigue al guion es de su autor.
    let last = last.split('!').next().unwrap_or(last);
    match last.rsplit_once('_') {
        Some((name, code)) if code.len() == 13 => name.into(),
        _ => last.trim().into(),
    }
}
/// La clase de una aplicación por su ruta, su identificador o su nombre.
pub fn category(names: &[&str]) -> Option<&'static str> {
    let names: Vec<String> = names
        .iter()
        .map(|n| plain(n))
        .filter(|n| !n.is_empty())
        .collect();
    KNOWN
        .iter()
        .find(|(_, words)| {
            words.split('|').any(|w| match w.strip_prefix('=') {
                Some(whole) => names.iter().any(|n| n == whole),
                None => names.iter().any(|n| n.contains(w)),
            })
        })
        .map(|k| k.0)
}
/// Va leyendo los números y las letras de un trazo.
struct Reader<'a> {
    words: std::str::SplitWhitespace<'a>,
    from: [f32; 2],
    k: f32,
}
impl Reader<'_> {
    fn size(&mut self) -> f32 {
        let word = self.words.next().and_then(|w| w.parse::<f32>().ok());
        word.unwrap_or(0.) * self.k
    }
    fn at(&mut self) -> [f32; 2] {
        let (x, y) = (self.size(), self.size());
        [self.from[0] + x, self.from[1] + y]
    }
}
fn track(text: &str, [x, y, side]: [f32; 3]) -> Track {
    let p = Track::new();
    let mut r = Reader {
        words: text.split_whitespace(),
        from: [x, y],
        k: side / 100.,
    };
    let mut now = [0.; 2];
    while let Some(word) = r.words.next() {
        match word {
            "M" => {
                p.start();
                now = r.at()
            }
            "L" => {
                let to = r.at();
                p.line(now, to);
                now = to
            }
            "C" => {
                let (a, b, to) = (r.at(), r.at(), r.at());
                p.bend(now, a, b, to);
                now = to
            }
            "Z" => p.close(),
            "O" => {
                let ([cx, cy], rx, ry) = (r.at(), r.size(), r.size());
                p.add_oval([cx - rx, cy - ry, rx * 2., ry * 2.])
            }
            "R" => {
                let ([l, t], w, h, round) = (r.at(), r.size(), r.size(), r.size());
                p.start();
                p.add_round([l, t, w, h], round)
            }
            "G" => {
                let (at, out, inside) = (r.at(), r.size(), r.size());
                let teeth = (r.size() / r.k.max(0.001)).round() as usize;
                gear(&p, at, out, inside, teeth.clamp(3, 16))
            }
            _ => {}
        }
    }
    p
}
/// Una rueda dentada con los dientes apenas más angostos en la punta.
fn gear(p: &Track, [cx, cy]: [f32; 2], out: f32, inside: f32, teeth: usize) {
    let step = std::f32::consts::TAU / teeth as f32;
    let at = |r: f32, a: f32| [cx + r * a.sin(), cy - r * a.cos()];
    let mut points = vec![];
    for i in 0..teeth {
        let a = i as f32 * step;
        for (r, d) in [(inside, -0.32), (out, -0.2), (out, 0.2), (inside, 0.32)] {
            points.push(at(r, a + d * step))
        }
        // El fondo entre dos dientes sigue el círculo.
        for d in [0.4, 0.5, 0.6] {
            points.push(at(inside, a + d * step))
        }
    }
    p.start();
    for pair in points.windows(2) {
        p.line(pair[0], pair[1])
    }
    p.close()
}
/// Dibuja un signo en un cuadrado. La media tinta es transparencia.
pub fn draw(b: &Canvas, drawing: &str, area: [f32; 3], color: u32) {
    let k = area[2] / 100.;
    let strong = (color >> 24) as f32 / 255.;
    for step in drawing.split('|') {
        let (how, shape) = step.split_once(' ').unwrap_or((step, ""));
        let (kind, width) = how.split_at(1);
        let p = track(shape, area);
        let ink = match kind {
            "h" => Fill::Flat(alpha(color, 0.55 * strong)),
            "x" => Fill::Flat(0),
            _ => Fill::Flat(color),
        };
        let one = || match width.parse::<f32>() {
            Ok(width) => b.follow(&p, width * k, &ink),
            Err(_) => b.paint(&p, &ink),
        };
        if kind == "x" {
            b.erase(one)
        } else {
            one()
        }
    }
}
#[test]
fn known_apps_find_their_sign() {
    for (name, sign) in [
        (
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "navegador",
        ),
        ("MSEdge", "navegador"),
        ("Microsoft.Windows.Explorer", "carpeta"),
        ("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "terminal"),
        ("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "notas"),
        (
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            "calculadora",
        ),
        ("Microsoft.Paint_8wekyb3d8bbwe!App", "diseno"),
        (
            "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
            "musica",
        ),
        ("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", "reloj"),
        (r"C:\Menu\Visual Studio Code.lnk", "codigo"),
        (
            r"C:\Users\x\AppData\Local\Programs\Microsoft VS Code\Code.exe",
            "codigo",
        ),
        (r"C:\Menu\Outlook (classic).lnk", "correo"),
        (r"C:\Menu\Excel.lnk", "hoja"),
        (r"C:\Menu\Word.lnk", "documento"),
        (r"C:\Menu\Steam.lnk", "juegos"),
    ] {
        assert_eq!(category(&[name]), Some(sign), "{name}")
    }
    // La carpeta donde está instalada no cuenta, y un nombre parecido tampoco.
    for name in [
        r"C:\Steam\herramienta.exe",
        "wordle",
        "codec",
        "",
        "veil:navegador",
    ] {
        assert_eq!(category(&[name]), None, "{name}")
    }
    for (id, _) in KNOWN {
        assert!(drawing(id).is_some(), "{id}")
    }
}
#[test]
fn every_sign_is_centered() {
    crate::draw::init();
    for (id, _, picture) in SIGNS {
        let b = Canvas::new(100, 100);
        b.clear();
        draw(&b, picture, [0., 0., 100.], !0);
        let (mut l, mut t, mut r, mut d) = (100, 100, 0, 0);
        for i in 0..10_000 {
            let (x, y) = (i % 100, i / 100);
            if b.pixel(x, y) >> 24 > 90 {
                (l, t, r, d) = (l.min(x), t.min(y), r.max(x), d.max(y))
            }
        }
        // Entra en su cuadro, lo aprovecha y no queda corrido.
        assert!(
            l >= 4 && t >= 4 && r <= 95 && d <= 95,
            "{id}: {l} {t} {r} {d}"
        );
        assert!((r - l).max(d - t) >= 66, "{id}: {l} {t} {r} {d}");
        assert!(
            (l - (99 - r)).abs() <= 6 && (t - (99 - d)).abs() <= 8,
            "{id}: {l} {t} {r} {d}"
        );
    }
}
