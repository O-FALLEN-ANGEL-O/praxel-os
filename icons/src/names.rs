//! What icons are called, and which one belongs to which app. Every set has its own words for the same thing:
//! a bin is "delete" in Material, "trash" in Font Awesome and "user-trash" on a Linux desktop.
use std::collections::HashMap;

/// The looks one set can have, and the words they go by in file and folder names.
pub const STYLES: [(&str, &[&str]); 13] = [
    ("filled", &["filled", "fill", "solid", "baseline", "materialicons", "fill1"]),
    (
        "outlined",
        &[
            "outlined",
            "outline",
            "line",
            "regular",
            "linear",
            "stroke",
            "materialiconsoutlined",
            "materialsymbolsoutlined",
        ],
    ),
    ("round", &["round", "rounded", "materialiconsround", "materialsymbolsrounded"]),
    ("sharp", &["sharp", "materialiconssharp", "materialsymbolssharp"]),
    ("round-filled", &["roundfilled", "roundedfilled", "roundfill", "roundedfill", "solidrounded", "filledrounded"]),
    ("sharp-filled", &["sharpfilled", "sharpfill", "solidsharp", "filledsharp"]),
    ("two-tone", &["twotone", "duotone", "materialiconstwotone"]),
    ("bold", &["bold"]),
    ("light", &["light"]),
    ("thin", &["thin"]),
    ("dark", &["dark"]),
    ("symbolic", &["symbolic"]),
    ("color", &["color", "colored", "colour"]),
];
fn style(word: &str) -> Option<&'static str> {
    STYLES.iter().find(|s| s.1.contains(&word)).map(|s| s.0)
}
/// Folders that say how a file was made and not what it shows.
const HOLDERS: [&str; 26] = [
    "svg",
    "svgs",
    "png",
    "pngs",
    "webp",
    "web",
    "android",
    "ios",
    "src",
    "source",
    "res",
    "assets",
    "icons",
    "icon",
    "black",
    "white",
    "default",
    "production",
    "production ready",
    "optimized",
    "dist",
    "package",
    "scalable",
    "svg production",
    "files",
    "images",
];

/// "FileManager", "file-manager" and "file_manager" are two words each.
pub fn words(s: &str) -> Vec<String> {
    let (mut v, mut w, mut low) = (vec![], String::new(), false);
    for c in s.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && low) {
            if !w.is_empty() {
                v.push(std::mem::take(&mut w));
            }
            low = false;
        }
        if c.is_alphanumeric() {
            low = c.is_lowercase();
            w.extend(c.to_lowercase());
        }
    }
    if !w.is_empty() {
        v.push(w);
    }
    v
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}
/// "24", "24px", "48dp" and "64x64", but not the 80 in "battery 80".
fn size(w: &str) -> Option<u32> {
    let n = w.trim_end_matches("px").trim_end_matches("dp").trim_end_matches("pt");
    let n = n.split_once('x').filter(|(a, b)| a == b).map_or(n, |x| x.0);
    let v = if digits(n) { n.parse().ok()? } else { return None };
    (if w == n { [12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 512].contains(&v) } else { (8..=2048).contains(&v) })
        .then_some(v)
}
fn setting(w: &str) -> bool {
    ["fill", "wght", "grad", "gradn", "opsz"].iter().any(|p| w.strip_prefix(p).is_some_and(digits))
}
pub struct Name {
    /// Words with spaces between them.
    pub name: String,
    pub style: &'static str,
    /// The style is only the last word, which may mean something else: "format bold", "battery light".
    pub maybe: bool,
}
/// What a file in a set shows, from its name, or from its folder when the file is called "24px.svg".
pub fn of(path: &str) -> Option<Name> {
    let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let file = parts.pop()?;
    let stem = file.rsplit_once('.').map_or(file, |x| x.0).split('@').next()?;
    let mut w = words(stem);
    let (mut own, mut maybe) = ("", false);
    // Google's downloads: "baseline_home_black_24dp", "home_24dp_E3E3E3_FILL0_wght400_GRAD0_opsz24".
    let sized = w.len() > 1 && w.iter().skip(1).any(|x| size(x).is_some());
    while let Some(l) = w.last() {
        if l == "fill1" {
            own = "filled";
        }
        let paint = sized
            && (["black", "white", "grey", "gray"].contains(&l.as_str())
                || (l.len() == 6 && l.bytes().all(|c| c.is_ascii_hexdigit()) && l.bytes().any(|c| c.is_ascii_digit())));
        if size(l).is_some() || setting(l) || paint {
            w.pop();
        } else {
            break;
        }
    }
    if w.len() > 1 && ["ic", "icon", "icons"].contains(&w[0].as_str()) {
        w.remove(0);
        if w.len() > 1 && w[0] == "fluent" {
            w.remove(0);
        }
    }
    if sized && w.len() > 1 && ["baseline", "outline", "round", "sharp", "twotone"].contains(&w[0].as_str()) {
        own = style(&w.remove(0)).unwrap_or("");
    }
    let mut folder = "";
    for p in parts.iter().rev() {
        let f = words(p);
        let all = f.concat();
        let known = [&all].into_iter().chain(f.iter().rev()).find_map(|x| style(x)).filter(|_| {
            f.len() < 3 && f.iter().all(|x| style(x).is_some() || size(x).is_some() || x == "two" || x == "tone")
                || style(&all).is_some()
        });
        if let Some(s) = known {
            if folder.is_empty() {
                folder = s;
            }
        } else if w.is_empty()
            && !f.is_empty()
            && !HOLDERS.contains(&f.join(" ").as_str())
            && !["drawable", "mipmap"].contains(&f[0].as_str())
            && !f.iter().any(|x| size(x).is_some())
        {
            w = f;
        }
    }
    if w.is_empty() {
        return None;
    }
    if own.is_empty() {
        own = folder;
    }
    if let Some(s) = w.last().and_then(|x| style(x)).filter(|_| own.is_empty() && w.len() > 1) {
        // Fluent writes "home 24 regular".
        if w.len() > 2 && size(&w[w.len() - 2]).is_some() {
            w.truncate(w.len() - 2);
        } else {
            maybe = true;
        }
        own = s;
    }
    Some(Name { name: w.join(" ").chars().take(60).collect(), style: own, maybe })
}

/// Words that do not change what an icon stands for: "google_files", "settings_2", "system_settings".
const LOOSE: [&str; 46] = [
    "google",
    "android",
    "app",
    "apps",
    "samsung",
    "miui",
    "xiaomi",
    "mi",
    "oneplus",
    "huawei",
    "honor",
    "oppo",
    "vivo",
    "realme",
    "sony",
    "lg",
    "htc",
    "motorola",
    "moto",
    "asus",
    "nokia",
    "pixel",
    "aosp",
    "lineage",
    "lineageos",
    "stock",
    "default",
    "generic",
    "system",
    "new",
    "old",
    "alt",
    "alternative",
    "mobile",
    "client",
    "official",
    "beta",
    "simple",
    "fossify",
    "org",
    "com",
    "gnome",
    "kde",
    "utilities",
    "preferences",
    "icon",
];
fn core(name: &str) -> String {
    name.split(' ').filter(|w| !LOOSE.contains(w) && !digits(w)).collect()
}
fn tight(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// "home outline" without its last word, when that is its style.
fn bare(name: &str, is: &str) -> Option<String> {
    let (a, b) = name.rsplit_once(' ')?;
    style(b).filter(|s| is.rsplit('-').next() == Some(*s) || *s == is).map(|_| a.to_string())
}

/// Finds icons by what they are called.
#[derive(Default)]
pub struct Index {
    /// Numbers of icons, and whether a word for the style was left out of the name.
    exact: HashMap<String, Vec<(u32, bool)>>,
    core: HashMap<String, Vec<(u32, bool)>>,
    styles: Vec<&'static str>,
    apps: HashMap<String, u32>,
}
impl Index {
    /// Takes the name, a second name and the style of every icon, and which app each was made for.
    pub fn new<'a>(
        all: impl Iterator<Item = (&'a str, Option<&'a str>, &'a str)>,
        apps: impl Iterator<Item = (&'a str, u32)>,
    ) -> Index {
        let mut x = Index { apps: apps.map(|(k, v)| (k.to_ascii_lowercase(), v)).collect(), ..Default::default() };
        for (i, (name, label, s)) in all.enumerate() {
            x.styles.push(STYLES.iter().find(|k| k.0 == s).map_or("", |k| k.0));
            let label = label.map(|l| words(l).join(" ")).unwrap_or_default();
            for (n, cut) in [(Some(name.to_string()), false), (Some(label), false), (bare(name, s), true)] {
                let Some(n) = n else { continue };
                for (m, k) in [(&mut x.exact, tight(&n)), (&mut x.core, core(&n))] {
                    if !k.is_empty() {
                        let v = m.entry(k).or_default();
                        if v.last().map(|l| l.0) != Some(i as u32) {
                            v.push((i as u32, cut));
                        }
                    }
                }
            }
        }
        x
    }
    /// The icon for the first of these words that has one. A word with a point in it is an Android app.
    pub fn find<'a>(&self, terms: impl IntoIterator<Item = &'a str>, style: &str) -> Option<u32> {
        let best = |v: &Vec<(u32, bool)>| {
            v.iter()
                .rev()
                .min_by_key(|&&(i, cut)| match self.styles[i as usize] {
                    s if s == style => (0, cut),
                    "" => (1, cut),
                    s => (2 + STYLES.iter().position(|k| k.0 == s).unwrap_or(0), cut),
                })
                .map(|x| x.0)
        };
        for t in terms {
            let t = t.trim();
            if t.contains('.') {
                if let Some(i) = self.apps.get(&t.to_ascii_lowercase()) {
                    return Some(*i);
                }
                continue;
            }
            let k = tight(t);
            if k.is_empty() {
                continue;
            }
            if let Some(i) = self.exact.get(&k).or_else(|| self.core.get(&k)).and_then(best) {
                return Some(i);
            }
        }
        None
    }
}

/// The apps and tools of PraxelOS and its store.
const APPS: &[(&str, &str)] = &[
    ("files", "file manager,my files,file explorer,explorer,file browser,com.google.android.apps.nbu.files,com.google.android.documentsui,com.android.documentsui,com.sec.android.app.myfiles,com.mi.android.globalfileexplorer,me.zhanghai.android.files,system file manager,folder,files,documents"),
    ("terminal", "terminal,terminal emulator,termux,console,konsole,com.termux,shell,juicessh,connectbot,code tags"),
    ("monitor", "system monitor,task manager,resource monitor,activity monitor,monitoring,monitor heart,performance,cpu z,device care,speedometer,gauge,speed,tachometer,cpu"),
    ("store", "app store,play store,store,software center,software store,software,software install,com.android.vending,f droid,aurora store,market,shop,storefront,shopping bag,bag"),
    ("containers", "containers,docker,portainer,container,boxes,package,deployed code,cubes,view in ar,package variant,cube"),
    ("services", "services,service manager,miscellaneous services,processes,tasker,automation,gears,cogs,manufacturing,settings applications,build,tune"),
    ("network", "network,network manager,network workgroup,preferences system network,lan,hub,sitemap,share nodes,diagram 3,connections,fing,com.overlook.android.fing,wifi,wi fi"),
    ("updates", "software update,system update,updates,update,updater,update manager,software updater,browser updated,update disabled,system update alt,download"),
    ("schedule", "scheduler,clock,alarm clock,alarm,alarms,com.google.android.deskclock,com.android.deskclock,schedule,calendar,timer"),
    ("servers", "servers,server,network server,termius,ssh,dns,hard drives,storage,server network"),
    ("activity", "history,activity,activity log,logs,log,journal,logs viewer,timeline,receipt long,clock rotate left,list alt"),
    ("backups", "backup,backups,backup and restore,deja dup,time machine,swift backup,titanium backup,preferences system backup,cloud backup,backup restore,restore,cloud upload,archive"),
    ("people", "contacts,people,users,system users,address book,accounts,phonebook,com.google.android.contacts,com.android.contacts,com.samsung.android.app.contacts,group,account group,account multiple"),
    ("domains", "domains,dns manager,web browser,browser,internet,internet web browser,language,public,globe,web,earth,world"),
    ("projects", "projects,project,deploy,rocket launch,rocket,applications development,development,briefcase,work,build circle"),
    ("ai", "ai,assistant,ai assistant,gemini,chatbot,com.google.android.apps.googleassistant,smart toy,robot,bot,auto awesome,creation,sparkles,psychology,brain"),
    ("settings", "settings,system settings,control center,preferences,preferences system,com.android.settings,systemsettings,cog,gear"),
    ("music", "music,music player,audio player,multimedia audio player,com.google.android.music,library music,music note,audio,player"),
    ("library", "movie,movies,films,film,videos,video player,multimedia video player,video,media player,gallery,video library,vlc"),
    ("reader", "books,ebook reader,e book reader,reader,ereader,play books,book,menu book,book open,library,auto stories"),
    ("start", "first steps,getting started,welcome,tour,gnome tour,org.gnome.tour,plasma welcome,org.kde.plasma welcome,tips,footprint,footprints,shoe prints,steps,hiking,person hiking,walk,directions walk,person walking"),
    ("launcher", "app drawer,all apps,launcher,app launcher,applications,view app grid,apps drawer,start here,apps,grid view,view grid,grid"),
    ("actual", "actual,actual budget"),
    ("adminer", "adminer,phpmyadmin"),
    ("audiobookshelf", "audiobookshelf,audio bookshelf,com.audiobookshelf.app"),
    ("cloudflared", "cloudflare,cloudflared,cloudflare tunnel,cloudflare zero trust,com.cloudflare.onedotonedotonedotone"),
    ("code-server", "code server,vscode,visual studio code,vs code,visual studio,vscodium,microsoft visual studio code,com.visualstudio.code"),
    ("freshrss", "freshrss,feedly,feeder,readrops"),
    ("gitea", "gitea,forgejo,gitnex,org.mian.gitnex,git"),
    ("it-tools", "it tools"),
    ("jellyfin", "jellyfin,org.jellyfin.mobile,org.jellyfin.androidtv"),
    ("mariadb", "mariadb,mysql"),
    ("memos", "memos,moe memos,usememos,me.mudkip.moememos"),
    ("minecraft", "minecraft,com.mojang.minecraftpe,minecraft launcher"),
    ("navidrome", "navidrome,symfonium,subsonic,dsub,substreamer,subtracks,app.symfonik.music.player"),
    ("nextcloud", "nextcloud,com.nextcloud.client"),
    ("open-webui", "open webui"),
    ("postgres", "postgresql,postgres,pgadmin"),
    ("static-site", "nginx,static site"),
    ("stirling-pdf", "stirling pdf,pdf reader,acrobat reader,adobe reader,adobe acrobat,application pdf,pdf,picture as pdf,file pdf,file pdf box"),
    ("syncthing", "syncthing,com.nutomic.syncthingandroid,com.github.catfriend1.syncthingandroid"),
    ("uptime-kuma", "uptime kuma"),
    ("valkey", "valkey,redis"),
    ("vaultwarden", "vaultwarden,bitwarden,com.x8bit.bitwarden"),
    ("wordpress", "wordpress,org.wordpress.android"),
];
/// The small line signs of PraxelOS, by the names in ui/js/icons.js. The words of Material icons come first, then those
/// of other sets for the web, then the names every Linux desktop uses.
pub const SIGNS: &[(&str, &str)] = &[
    ("activity", "monitor heart,vital signs,activity,pulse,heart pulse,ecg heart,show chart,health,utilities system monitor"),
    ("archive", "archive,inventory 2,inventory,box archive,archive box,package x generic,folder tar"),
    ("arrow-down", "arrow downward,arrow down,arrow small down,south,go down"),
    ("arrow-left", "arrow back,arrow left,west,go previous"),
    ("arrow-up", "arrow upward,arrow up,north,go up"),
    ("bell", "notifications,bell,notification,alerts,preferences system notifications,notification symbolic"),
    ("book-open", "menu book,book open,auto stories,open book,book open page variant,book,books,x office address book,accessories dictionary"),
    ("bookmark", "bookmark,bookmarks,user bookmarks,bookmark new"),
    ("bot", "smart toy,robot,bot,robot 2,android,cpu chip"),
    ("boxes", "deployed code,boxes,widgets,view in ar,cubes,package variant,package,cube,packages"),
    ("brain-circuit", "psychology,brain circuit,brain,neurology,model training,head side virus,cpu,memory"),
    ("briefcase", "work,briefcase,business center,luggage,applications office"),
    ("calendar", "calendar today,calendar,calendar month,event,calendar blank,calendar days,x office calendar,office calendar"),
    ("camera", "photo camera,camera,camera alt,camera photo"),
    ("chart-line", "show chart,chart line,trending up,graph up,chart line variant,insights,monitoring,chart timeline variant,presentation chart line,analytics,utilities system monitor"),
    ("check", "check,done,checkmark,check lg,tick,object select,emblem ok,emblem default,dialog ok"),
    ("chef-hat", "restaurant,chef hat,restaurant menu,skillet,silverware fork knife,utensils,fork knife,tools kitchen 2,food,recipes,cooking"),
    ("chevron-down", "keyboard arrow down,expand more,chevron down,angle down,caret down,arrow down s,pan down,go down"),
    ("chevron-left", "chevron left,navigate before,angle left,caret left,arrow left s,keyboard arrow left,pan start,go previous"),
    ("chevron-right", "chevron right,navigate next,angle right,caret right,arrow right s,keyboard arrow right,pan end,go next"),
    ("circle-x", "close circle,circle x,x circle,circle xmark,times circle,cancel,highlight off,dialog error,process stop"),
    ("clapperboard", "movie,clapperboard,movie creation,film slate,local movies,movie open,clapperboard play,film,movies,video,videos,applications multimedia,camera video"),
    ("clipboard-paste", "content paste,clipboard paste,paste,clipboard,clipboard text,edit paste"),
    ("clock", "schedule,clock,access time,clock outline,time,clock three,preferences system time,document open recent"),
    ("cloud", "cloud,cloud queue,cloud storage,drive,folder remote,weather overcast"),
    ("cloud-cog", "cloud sync,cloud cog,cloud circle,cloud done,cloud network,cloud arrow up,cloud"),
    ("code", "code,code tags,code slash,brackets angle,code bracket,text x script,applications development"),
    ("code-xml", "code blocks,code xml,code slash,code braces,data object,terminal window,code,integration instructions,file code,editor,ide,accessories text editor,text editor"),
    ("cog", "settings,cog,gear,manufacturing,settings suggest,emblem system,preferences system"),
    ("container", "deployed code,container,docker,view in ar,package,cube,inventory,box seam"),
    ("copy", "content copy,copy,file copy,copy all,clone,edit copy"),
    ("cpu", "cpu,cpu 64 bit,memory,developer board,microchip,chip,processor"),
    ("database", "database,storage,data table,data usage,databases,drive multidisk"),
    ("database-zap", "lightning database,database bolt,database,storage,dataset,bolt,electric bolt,lightning bolt"),
    ("download", "download,file download,arrow down to line,tray arrow down,arrow down tray,downloads,emblem downloads,folder download,document save"),
    ("ellipsis", "more horiz,ellipsis,dots horizontal,dots three,three dots,ellipsis horizontal,dots,view more horizontal"),
    ("ellipsis-vertical", "more vert,ellipsis vertical,dots vertical,dots three vertical,three dots vertical,view more,open menu"),
    ("external-link", "open in new,external link,launch,arrow up right from square,box arrow up right,arrow square out,arrow top right on square,share external,window new,emblem symbolic link"),
    ("eye", "visibility,eye,remove red eye,preview,view reveal,view visible"),
    ("eye-off", "visibility off,eye off,eye slash,eye closed,view conceal,view hidden"),
    ("feather", "edit note,feather,history edu,stylus,draw,quill,pen fancy,feather pointed,notes,writer,document edit,accessories text editor"),
    ("file", "draft,file,insert drive file,file outline,file earmark,document,note,text x generic"),
    ("file-archive", "folder zip,file archive,file zip,file zipper,zip box,file earmark zip,archive,zip,package x generic"),
    ("file-plus", "note add,file plus,file add,file earmark plus,document plus,document new"),
    ("file-text", "description,file text,article,file document,file lines,text snippet,file earmark text,document text,x office document,text x generic"),
    ("film", "movie,film,theaters,filmstrip,film strip,video,video x generic"),
    ("fingerprint", "fingerprint,finger print,auth fingerprint,fingerprint gui"),
    ("folder", "folder,folders"),
    ("footprints", "footprint,footprints,shoe prints,steps,hiking,person hiking,walk,directions walk,person walking"),
    ("folder-plus", "create new folder,folder plus,folder add,new folder,folder new"),
    ("gamepad-2", "sports esports,gamepad variant,controller,game controller,gamepad 2,gamepad,videogame asset,device gamepad 2,joystick,games,play games,input gaming,applications games"),
    ("gauge", "speed,gauge,speedometer,gauge high,speedometer2,dashboard speed,power profile performance,utilities system monitor"),
    ("git-branch", "account tree,git branch,source branch,code branch,branch,fork right,commit,git"),
    ("globe", "language,globe,public,web,world,earth,browser,internet,applications internet,web browser"),
    ("graduation-cap", "school,graduation cap,mortarboard,academic cap,applications education,applications science"),
    ("hard-drive", "hard drive,harddisk,hard disk,hdd,hard drives,device hdd,storage,disk,drive harddisk"),
    ("headphones", "headphones,headset,headphones simple,podcasts,podcast,audiobooks,audio headphones"),
    ("heart", "favorite,heart,favourite,emblem favorite"),
    ("history", "history,clock rotate left,clock counter clockwise,clock history,manage history,document open recent"),
    ("house", "home,house,house chimney,go home,user home"),
    ("image", "image,photo,insert photo,picture,image outline,photos,gallery,image x generic,emblem photos"),
    ("info", "info circle,circle info,information,info,information circle,dialog information,help about"),
    ("key-round", "key,vpn key,key round,password,password manager,passwords,authenticator,dialog password"),
    ("keyboard", "keyboard,input keyboard"),
    ("layout-grid", "grid view,layout grid,apps,view grid,squares four,grid,dashboard,squares 2x2,table cells large,view app grid"),
    ("link", "link,link variant,link 45deg,insert link"),
    ("list", "format list bulleted,list,view list,list ul,list bullet,list bullets"),
    ("lock", "lock,https,lock closed,system lock screen,changes prevent"),
    ("log-out", "logout,log out,sign out,exit to app,box arrow right,right from bracket,arrow right start on rectangle,system log out,application exit"),
    ("logs", "receipt long,logs,list alt,subject,notes,text box,journal text,scroll,article,file lines,notepad,text x log,utilities log viewer"),
    ("mail", "mail,email,envelope,letter,mail unread,emblem mail,internet mail"),
    ("map", "map,maps,find location,mark location"),
    ("maximize-2", "open in full,maximize 2,arrow expand,arrows angle expand,up right and down left from center,arrows out simple,arrows pointing out,fullscreen,maximize,expand,view fullscreen"),
    ("memory-stick", "memory alt,memory stick,ram,sd card,memory,device sd card,sd,media flash"),
    ("menu", "menu,bars,hamburger,list,bars 3,open menu,application menu"),
    ("message-circle", "chat bubble,message circle,chat,message,comment,forum,chat circle,chat outline,messages,user available,internet chat"),
    ("minus", "remove,minus,horizontal rule,dash,dash lg,list remove"),
    ("monitor", "desktop windows,monitor,computer,display,desktop,device desktop,computer desktop,video display,user desktop"),
    ("moon", "dark mode,weather night,moon,nightlight,bedtime,moon stars,weather clear night,night light"),
    ("music", "music note,music,library music,music note beamed,musical note,music player,songs,audio x generic,folder music"),
    ("network", "lan,network,hub,device hub,network wired,sitemap,diagram 3,circle nodes,share network,network workgroup"),
    ("newspaper", "newspaper,feed,news,article,newspaper variant,internet news reader"),
    ("package", "package 2,package,inventory 2,box,box seam,package variant closed,cube,package x generic"),
    ("palette", "palette,color lens,swatch,applications graphics,preferences color"),
    ("pen-tool", "draw,pen tool,design services,vector bezier,pen nib,stylus note,gesture,vector pen,whiteboard,sketch,paint"),
    ("pencil", "edit,pencil,mode edit,create,pen,document edit"),
    ("pickaxe", "construction,pickaxe,hardware,hammer,handyman,person digging"),
    ("play", "play arrow,play,player play,media playback start"),
    ("plus", "add,plus,plus lg,list add"),
    ("power", "power settings new,power,power off,mode off on,system shutdown"),
    ("refresh-cw", "sync,refresh cw,refresh,autorenew,cached,arrows rotate,arrow repeat,arrows clockwise,arrow path,arrow clockwise,view refresh,emblem synchronizing"),
    ("rocket", "rocket launch,rocket,system run"),
    ("rotate-cw", "restart alt,rotate cw,restart,reload,refresh,rotate right,arrow clockwise,arrow rotate right,system reboot,object rotate right"),
    ("rss", "rss feed,rss,square rss,rss reader,feed,feeds,application rss+xml"),
    ("save", "content save,floppy disk,floppy,save,device floppy,document save,media floppy"),
    ("scissors", "content cut,scissors,cut,edit cut"),
    ("search", "search,magnify,magnifying glass,find,system search,edit find"),
    ("server", "dns,server,hdd stack,hard drives,server stack,storage,network server"),
    ("settings", "settings,gear,cog,cog 6 tooth,gear six,preferences system,emblem system"),
    ("shield", "shield,security,verified user,gpp good,shield halved,security high,security medium"),
    ("shopping-cart", "shopping cart,cart,cart shopping"),
    ("smartphone", "smartphone,phone android,cellphone,mobile screen,device mobile,phone iphone,mobile,phone"),
    ("square", "check box outline blank,checkbox blank outline,square outline,square,crop square,rectangle,checkbox blank"),
    ("star", "star,grade,starred,emblem favorite"),
    ("sticky-note", "sticky note 2,sticky note,sticky,note,note sticky,notes,keep notes,memo,x office note,accessories text editor"),
    ("store", "storefront,store,shop,shopping bag,local mall,bag,building storefront,system software install"),
    ("sun", "light mode,sun,wb sunny,sunny,brightness 7,white balance sunny,brightness high,weather clear,display brightness"),
    ("table-2", "table chart,table 2,table view,table,table cells,grid on,sheets,spreadsheet,x office spreadsheet"),
    ("terminal", "terminal,console,prompt,terminal 2,command line,utilities terminal"),
    ("trash-2", "delete,trash 2,trash,trash can,bin,delete outline,garbage,edit delete,user trash"),
    ("triangle-alert", "warning,triangle alert,alert triangle,exclamation triangle,triangle exclamation,alert,report problem,dialog warning"),
    ("undo-2", "undo,undo 2,arrow counterclockwise,arrow u up left,arrow counter clockwise,rotate left,arrow uturn left,edit undo"),
    ("upload", "upload,file upload,publish,tray arrow up,arrow up from bracket,arrow up tray,document send"),
    ("user", "person,user,account,account circle,profile,avatar default,user identity"),
    ("wallet", "account balance wallet,wallet,wallet 2,wallet2,money,budget,finance,bank"),
    ("workflow", "schema,workflow,flowsheet,account tree,sitemap,diagram project,diagram 2,flow arrow,automation"),
    ("wrench", "build,wrench,handyman,tools,construction,tool,applications system,preferences other"),
    ("x", "close,x,clear,xmark,x lg,times,x mark,window close"),
    ("zap", "lightning bolt,zap,electric bolt,flash on,bolt,lightning,lightning charge,flash"),
    ("columns-2", "splitscreen right,columns 2,view column,view column 2,columns,layout split,vertical split,table columns,layout columns,view week"),
    ("users", "account group,account multiple,group,users,people,user group,system users"),
    ("sparkles", "auto awesome,sparkles,creation,stars,wand magic sparkles,magic,shimmer"),
    ("cloud-rain", "rainy,cloud rain,weather rainy,rainy light,cloud showers heavy,water drop,umbrella,weather showers"),
    ("cloud-snow", "weather snowy,cloud snow,cloudy snowing,snowing,snowflake,ac unit,weather snow"),
    ("cloud-lightning", "thunderstorm,cloud lightning,weather lightning,cloud bolt,weather storm"),
    ("send", "send,paper plane,paper airplane,paper plane tilt,share,document send,mail send"),
    ("puzzle", "extension,puzzle,puzzle piece,application x addon"),
];
/// Kinds of files, by the names in ui/js/art/things.js. The words of Linux desktops come first.
pub const FILES: &[(&str, &str)] = &[
    ("folder", "folder,inode directory,default folder,directory"),
    ("file", "text x generic template,unknown,file,default file,application x generic,document"),
    ("text", "text x generic,text plain,text,txt,x office document,document,word"),
    ("code", "text x script,text x source,text html,application x javascript,code,html,text x python,javascript,json"),
    ("sheet", "x office spreadsheet,spreadsheet,text csv,excel,table,csv"),
    ("pdf", "application pdf,pdf,acrobat"),
    ("image", "image x generic,image,picture,photo,photos,gallery"),
    ("audio", "audio x generic,audio,music"),
    ("video", "video x generic,video,movie,videos"),
    ("archive", "package x generic,application zip,application x archive,archive,zip,application x compressed tar"),
    ("trash", "user trash,trash,recycle bin,trash can"),
    ("disk", "drive harddisk,hard drive,harddisk,disk"),
];
/// Addresses whose first part matters more than the site they belong to.
const SITES: &[(&str, &str)] = &[
    ("mail.google.", "gmail,mail,email,envelope"),
    ("drive.google.", "google drive,drive,cloud"),
    ("docs.google.", "google docs,docs"),
    ("calendar.google.", "google calendar,calendar"),
    ("maps.google.", "google maps,maps,map"),
    ("photos.google.", "google photos,photos,photo library,images,image"),
    ("meet.google.", "google meet,meet,video call,camera video,video"),
    ("keep.google.", "google keep,keep notes,keep"),
    ("translate.google.", "google translate,translate"),
    ("chat.openai.", "chatgpt,openai"),
    ("chatgpt.", "chatgpt,openai"),
    ("gemini.google.", "gemini"),
    ("claude.ai", "claude,claude ai"),
    ("console.cloud.google.", "google cloud"),
    ("music.youtube.", "youtube music"),
    ("studio.youtube.", "youtube studio"),
    ("web.whatsapp.", "whatsapp"),
    ("web.telegram.", "telegram"),
    ("t.me", "telegram"),
    ("x.com", "x twitter,twitter,x"),
    ("twitter.", "twitter,x"),
    ("outlook.", "outlook"),
    ("news.ycombinator.", "hacker news,y combinator,ycombinator"),
    ("console.aws.", "aws,amazon web services"),
    ("cloud.oracle.", "oracle,oracle cloud"),
];

fn list(t: &str) -> impl Iterator<Item = &str> {
    t.split(',')
}
fn of_table<'a>(t: &[(&'a str, &'a str)], k: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    list(t.iter().find(|x| x.0 == k).map_or("", |x| x.1))
}
/// Something that needs an icon.
#[derive(serde::Deserialize, Debug, Default)]
pub struct Want {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The small sign it has now, which tells what kind of app it is.
    #[serde(default)]
    pub sign: String,
    #[serde(default)]
    pub url: String,
}
impl Want {
    fn host(&self) -> Option<String> {
        let h = self.url.split_once("://")?.1.split(['/', '?', '#']).next()?.rsplit('@').next()?;
        Some(h.split(':').next()?.trim_start_matches("www.").to_ascii_lowercase()).filter(|h| !h.is_empty())
    }
    /// The icon for it, and whether that is its own or one for its kind.
    pub fn find(&self, x: &Index, style: &str) -> Option<(u32, bool)> {
        let id = self.id.trim_start_matches("app-").trim_start_matches("plugin-");
        if let Some(h) = self.host() {
            let site = SITES
                .iter()
                .find(|s| h.starts_with(s.0) || h.contains(&format!(".{}", s.0)))
                .into_iter()
                .flat_map(|s| list(s.1));
            let parts: Vec<&str> = h.split('.').collect();
            let end = if parts.len() > 2 && ["co", "com", "org", "net", "gov", "ac"].contains(&parts[parts.len() - 2]) {
                3
            } else {
                2
            };
            let main = parts.len().checked_sub(end).map_or(h.as_str(), |i| parts[i]);
            let more = [main, self.name.as_str(), parts[0]]
                .into_iter()
                .filter(|p| p.len() > 1 && !digits(p) && *p != "localhost");
            // A site without an icon of its own keeps its sign. One picture for all of them would tell nothing.
            return x.find(site.chain(more), style).map(|i| (i, true));
        }
        let own = of_table(APPS, id).chain([self.name.as_str(), id]);
        x.find(own, style).map(|i| (i, true)).or_else(|| x.find(of_table(SIGNS, &self.sign), style).map(|i| (i, false)))
    }
}
/// The icons a set has for a list such as the signs in the buttons.
pub fn all_of(t: &'static [(&'static str, &'static str)], x: &Index, style: &str) -> Vec<(&'static str, u32)> {
    t.iter().filter_map(|(k, w)| Some((*k, x.find(list(w).chain([*k]), style)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(p: &str) -> (String, &'static str) {
        of(p).map(|x| (x.name, x.style)).unwrap_or_default()
    }
    #[test]
    fn reads_names_of_every_set() {
        for (path, name, style) in [
            ("home_24dp_E3E3E3_FILL0_wght400_GRAD0_opsz24.svg", "home", ""),
            ("home_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg", "home", "filled"),
            ("baseline_home_24.xml", "home", "filled"),
            ("twotone_account_balance_wallet_black_48dp.png", "account balance wallet", "two-tone"),
            ("ic_delete_black_24dp.xml", "delete", ""),
            ("material-design-icons-master/src/action/home/materialiconsoutlined/24px.svg", "home", "outlined"),
            ("png/action/home/materialicons/48dp/2x/baseline_home_black_48dp.png", "home", "filled"),
            ("symbols/web/home/materialsymbolsrounded/home_fill1_24px.svg", "home", "filled"),
            ("package/two-tone/menu_book.svg", "menu book", "two-tone"),
            ("svgs/solid/house.svg", "house", "filled"),
            ("icons/house-fill.svg", "house fill", "filled"),
            ("assets/bold/house-bold.svg", "house bold", "bold"),
            ("node_modules/heroicons/24/outline/home.svg", "home", "outlined"),
            ("ic_fluent_home_24_regular.svg", "home", "outlined"),
            ("package/filled/format_bold.svg", "format bold", "filled"),
            ("package/round/play_circle_filled.svg", "play circle filled", "round"),
            ("hugeicons/solid-rounded/home.svg", "home", "round-filled"),
            ("hugeicons/stroke-rounded/home.svg", "home", "round"),
            ("svg/battery-80.svg", "battery 80", ""),
            ("svg/grid-3x3.svg", "grid 3x3", ""),
            ("alert-16.svg", "alert", ""),
            ("Papirus/64x64/apps/org.gnome.Terminal.svg", "org gnome terminal", ""),
            ("theme/scalable/places/user-trash-symbolic.svg", "user trash symbolic", "symbolic"),
            ("res/drawable-xxhdpi/file_manager.png", "file manager", ""),
            ("chart-line.svg", "chart line", "outlined"),
            ("360.svg", "360", ""),
            ("24px.svg", "", ""),
            ("play_store_2.png", "play store 2", ""),
            ("FileManager.png", "file manager", ""),
        ] {
            assert_eq!(n(path), (name.to_string(), style), "{path}");
        }
    }
    fn index(all: &[&str]) -> Index {
        let v: Vec<Name> = all.iter().filter_map(|p| of(p)).collect();
        Index::new(v.iter().map(|x| (x.name.as_str(), None, x.style)), [("com.Termux", 0u32)].into_iter())
    }
    #[test]
    fn finds_the_right_icon() {
        let all = [
            "zz.svg",
            "outlined/home.svg",
            "filled/home.svg",
            "google_play_store.png",
            "settings_2.png",
            "chart-line.svg",
            "folder-outline.svg",
            "folder.svg",
            "google.png",
            "youtube_music.png",
            "system_file_manager.png",
            "ic_fluent_home_24_regular.svg",
        ];
        let x = index(&all);
        let f = |t: &str, s: &str| x.find([t], s).map(|i| all[i as usize]);
        assert_eq!(f("home", "filled"), Some("filled/home.svg"));
        assert_eq!(f("home", "sharp"), Some("filled/home.svg"));
        assert_eq!(f("Play Store", ""), Some("google_play_store.png"));
        assert_eq!(f("settings", ""), Some("settings_2.png"));
        assert_eq!(f("folder", ""), Some("folder.svg"));
        let two = index(&["outlined/chat.svg", "outlined/chat_outline.svg"]);
        assert_eq!(two.find(["chat"], "outlined"), Some(0), "the whole name wins");
        assert_eq!(f("folder", "outlined"), Some("folder-outline.svg"));
        assert_eq!(f("chart line", ""), Some("chart-line.svg"));
        assert_eq!(f("com.termux", ""), Some("zz.svg"));
        assert_eq!((f("music", ""), f("play", ""), f("", "")), (None, None, None), "another brand is no match");
    }
    #[test]
    fn apps_get_their_own_or_one_for_their_kind() {
        let all = [
            "jellyfin.svg",
            "bitwarden.png",
            "cloud.svg",
            "file_manager.png",
            "github.png",
            "gmail.png",
            "globe.png",
            "grafana.png",
            "my_tool.png",
        ];
        let x = index(&all);
        let f = |id: &str, name: &str, sign: &str, url: &str| {
            Want { id: id.into(), name: name.into(), sign: sign.into(), url: url.into() }
                .find(&x, "")
                .map(|(i, own)| (all[i as usize], own))
        };
        assert_eq!(f("app-jellyfin", "Films", "clapperboard", ""), Some(("jellyfin.svg", true)));
        assert_eq!(f("app-vaultwarden", "Vaultwarden", "key-round", ""), Some(("bitwarden.png", true)));
        assert_eq!(f("app-nextcloud", "Nextcloud", "cloud", ""), Some(("cloud.svg", false)));
        assert_eq!(f("files", "Files", "folder", ""), Some(("file_manager.png", true)));
        assert_eq!(f("app-xyz", "My Tool", "box", ""), Some(("my_tool.png", true)));
        assert_eq!(f("link-1", "Code", "globe", "https://github.com/a/b"), Some(("github.png", true)));
        assert_eq!(f("link-2", "Post", "globe", "https://mail.google.com/mail/u/0"), Some(("gmail.png", true)));
        assert_eq!(f("link-3", "Charts", "globe", "http://grafana.example.org:3000/x"), Some(("grafana.png", true)));
        assert_eq!(f("link-4", "Mine", "globe", "https://letters.tidepool.example"), None);
        assert_eq!(f("link-5", "Local", "globe", "http://10.0.0.4:81"), None);
    }
    #[test]
    fn tables_have_no_doubles() {
        for t in [APPS, SIGNS, FILES] {
            for (i, x) in t.iter().enumerate() {
                assert!(!t[..i].iter().any(|y| y.0 == x.0), "{} is there twice", x.0);
                assert!(list(x.1).all(|w| !w.is_empty() && w == w.trim()), "{}", x.0);
            }
        }
    }
}
