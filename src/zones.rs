//! Encontrar una zona horaria por país, por ciudad o por su diferencia con la hora universal. Qué zona
//! usa cada país lo sabe `icu.dll`, que viene con Windows; acá van los nombres que le faltan.
//!
//! Se guarda la clave de Windows y, si se eligió un lugar, su nombre: «SA Pacific Standard Time|Lima».
//! Lima y Bogotá tienen la misma hora, y quien eligió Lima quiere leer Lima.
use crate::{rank::fold, system, wide};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::{c_char, c_void, CStr, CString},
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::System::LibraryLoader::*;

/// Ciudades que en español se escriben distinto.
const SPANISH: [(&str, &str); 107] = [
    ("Abu Dhabi", "Abu Dabi"),
    ("Addis Ababa", "Adís Abeba"),
    ("Algiers", "Argel"),
    ("Amman", "Amán"),
    ("Asuncion", "Asunción"),
    ("Athens", "Atenas"),
    ("Baghdad", "Bagdad"),
    ("Bahia", "Bahía"),
    ("Bahrain", "Baréin"),
    ("Baku", "Bakú"),
    ("Beijing", "Pekín"),
    ("Belem", "Belém"),
    ("Belgrade", "Belgrado"),
    ("Belize", "Belice"),
    ("Berlin", "Berlín"),
    ("Bogota", "Bogotá"),
    ("Brussels", "Bruselas"),
    ("Bucharest", "Bucarest"),
    ("Cairo", "El Cairo"),
    ("Canary Islands", "Islas Canarias"),
    ("Cancun", "Cancún"),
    ("Cape Town", "Ciudad del Cabo"),
    ("Cape Verde", "Cabo Verde"),
    ("Casablanca", "Casablanca"),
    ("Cayenne", "Cayena"),
    ("Chisinau", "Chisináu"),
    ("Cologne", "Colonia"),
    ("Copenhagen", "Copenhague"),
    ("Cordoba", "Córdoba"),
    ("Damascus", "Damasco"),
    ("Dhaka", "Daca"),
    ("Dubai", "Dubái"),
    ("Dublin", "Dublín"),
    ("Easter", "Isla de Pascua"),
    ("Edinburgh", "Edimburgo"),
    ("El Aaiun", "El Aaiún"),
    ("Fiji", "Fiyi"),
    ("Florence", "Florencia"),
    ("Frankfurt", "Fráncfort"),
    ("Geneva", "Ginebra"),
    ("Guatemala", "Ciudad de Guatemala"),
    ("Hamburg", "Hamburgo"),
    ("Havana", "La Habana"),
    ("Istanbul", "Estambul"),
    ("Jakarta", "Yakarta"),
    ("Jerusalem", "Jerusalén"),
    ("Johannesburg", "Johannesburgo"),
    ("Kaliningrad", "Kaliningrado"),
    ("Kathmandu", "Katmandú"),
    ("Khartoum", "Jartum"),
    ("Kyiv", "Kiev"),
    ("Kyoto", "Kioto"),
    ("Lisbon", "Lisboa"),
    ("London", "Londres"),
    ("Los Angeles", "Los Ángeles"),
    ("Luxembourg", "Luxemburgo"),
    ("Marseille", "Marsella"),
    ("Mauritius", "Mauricio"),
    ("Mazatlan", "Mazatlán"),
    ("Mecca", "La Meca"),
    ("Medellin", "Medellín"),
    ("Merida", "Mérida"),
    ("Mexico City", "Ciudad de México"),
    ("Milan", "Milán"),
    ("Monaco", "Mónaco"),
    ("Moscow", "Moscú"),
    ("Mumbai", "Bombay"),
    ("Munich", "Múnich"),
    ("Naples", "Nápoles"),
    ("New Delhi", "Nueva Delhi"),
    ("New Orleans", "Nueva Orleans"),
    ("New York", "Nueva York"),
    ("Nicosia", "Nicosia"),
    ("Noumea", "Numea"),
    ("Panama", "Ciudad de Panamá"),
    ("Paris", "París"),
    ("Philadelphia", "Filadelfia"),
    ("Port-au-Prince", "Puerto Príncipe"),
    ("Prague", "Praga"),
    ("Pyongyang", "Pionyang"),
    ("Rio de Janeiro", "Río de Janeiro"),
    ("Rome", "Roma"),
    ("Sakhalin", "Sajalín"),
    ("Sao Paulo", "São Paulo"),
    ("Sao Tome", "Santo Tomé"),
    ("Seoul", "Seúl"),
    ("Seville", "Sevilla"),
    ("Shanghai", "Shanghái"),
    ("Singapore", "Singapur"),
    ("Sofia", "Sofía"),
    ("St Johns", "San Juan de Terranova"),
    ("Stockholm", "Estocolmo"),
    ("Sydney", "Sídney"),
    ("Taipei", "Taipéi"),
    ("Tashkent", "Taskent"),
    ("Tbilisi", "Tiflis"),
    ("Tehran", "Teherán"),
    ("Tokyo", "Tokio"),
    ("Tripoli", "Trípoli"),
    ("Tunis", "Túnez"),
    ("Ulaanbaatar", "Ulán Bator"),
    ("Vienna", "Viena"),
    ("Volgograd", "Volgogrado"),
    ("Warsaw", "Varsovia"),
    ("Yekaterinburg", "Ekaterimburgo"),
    ("Yerevan", "Ereván"),
    ("Zurich", "Zúrich"),
];
/// Cómo se llama hoy una ciudad que ICU anota con su nombre de antes.
const TODAY: [(&str, &str); 11] = [
    ("Antarctica/DumontDUrville", "Dumont d’Urville"),
    ("Asia/Calcutta", "Kolkata"),
    ("Asia/Katmandu", "Kathmandu"),
    ("Asia/Rangoon", "Yangon"),
    ("Asia/Saigon", "Ho Chi Minh"),
    ("Atlantic/Canary", "Canary Islands"),
    ("Atlantic/Faeroe", "Faroe"),
    ("America/Godthab", "Nuuk"),
    ("America/Coral_Harbour", "Atikokan"),
    ("Europe/Kiev", "Kyiv"),
    ("Pacific/Truk", "Chuuk"),
];
/// Ciudades grandes sin zona propia, al lado de la que marca su hora.
const MORE: [(&str, &str, &str); 62] = [
    ("Asia/Shanghai", "CN", "Beijing"),
    ("Asia/Calcutta", "IN", "New Delhi"),
    ("Asia/Calcutta", "IN", "Mumbai"),
    ("Asia/Calcutta", "IN", "Bangalore"),
    ("Asia/Tokyo", "JP", "Osaka"),
    ("Asia/Tokyo", "JP", "Kyoto"),
    ("Asia/Dubai", "AE", "Abu Dhabi"),
    ("Asia/Riyadh", "SA", "Mecca"),
    ("Australia/Sydney", "AU", "Canberra"),
    ("Africa/Johannesburg", "ZA", "Cape Town"),
    ("Europe/Madrid", "ES", "Barcelona"),
    ("Europe/Madrid", "ES", "Valencia"),
    ("Europe/Madrid", "ES", "Seville"),
    ("Europe/Madrid", "ES", "Bilbao"),
    ("Europe/Rome", "IT", "Milan"),
    ("Europe/Rome", "IT", "Naples"),
    ("Europe/Rome", "IT", "Florence"),
    ("Europe/Paris", "FR", "Lyon"),
    ("Europe/Paris", "FR", "Marseille"),
    ("Europe/Berlin", "DE", "Munich"),
    ("Europe/Berlin", "DE", "Hamburg"),
    ("Europe/Berlin", "DE", "Frankfurt"),
    ("Europe/Berlin", "DE", "Cologne"),
    ("Europe/Zurich", "CH", "Geneva"),
    ("Europe/Lisbon", "PT", "Porto"),
    ("Europe/London", "GB", "Manchester"),
    ("Europe/London", "GB", "Edinburgh"),
    ("America/New_York", "US", "Miami"),
    ("America/New_York", "US", "Orlando"),
    ("America/New_York", "US", "Boston"),
    ("America/New_York", "US", "Washington"),
    ("America/New_York", "US", "Atlanta"),
    ("America/New_York", "US", "Philadelphia"),
    ("America/Chicago", "US", "Houston"),
    ("America/Chicago", "US", "Dallas"),
    ("America/Chicago", "US", "Austin"),
    ("America/Chicago", "US", "New Orleans"),
    ("America/Los_Angeles", "US", "San Francisco"),
    ("America/Los_Angeles", "US", "San Diego"),
    ("America/Los_Angeles", "US", "Seattle"),
    ("America/Los_Angeles", "US", "Las Vegas"),
    ("America/Toronto", "CA", "Montreal"),
    ("America/Toronto", "CA", "Ottawa"),
    ("America/Mexico_City", "MX", "Guadalajara"),
    ("America/Mexico_City", "MX", "Puebla"),
    ("America/Bogota", "CO", "Medellin"),
    ("America/Bogota", "CO", "Cali"),
    ("America/Bogota", "CO", "Cartagena"),
    ("America/Bogota", "CO", "Barranquilla"),
    ("America/Guayaquil", "EC", "Quito"),
    ("America/Lima", "PE", "Cusco"),
    ("America/Lima", "PE", "Arequipa"),
    ("America/Caracas", "VE", "Maracaibo"),
    ("America/Caracas", "VE", "Valencia"),
    ("America/La_Paz", "BO", "Santa Cruz"),
    ("America/La_Paz", "BO", "Cochabamba"),
    ("America/Santiago", "CL", "Valparaiso"),
    ("America/Buenos_Aires", "AR", "Rosario"),
    ("America/Buenos_Aires", "AR", "La Plata"),
    ("America/Sao_Paulo", "BR", "Rio de Janeiro"),
    ("America/Sao_Paulo", "BR", "Brasilia"),
    ("America/Havana", "CU", "Santiago de Cuba"),
];
/// La ciudad por la que se conoce cada zona. Windows las llama «Hora estándar del este».
const USUAL: [(&str, &str); 33] = [
    ("Eastern Standard Time", "New York"),
    ("Central Standard Time", "Chicago"),
    ("Mountain Standard Time", "Denver"),
    ("Pacific Standard Time", "Los Angeles"),
    ("Hawaiian Standard Time", "Honolulu"),
    ("Central Standard Time (Mexico)", "Mexico City"),
    ("SA Pacific Standard Time", "Bogota"),
    ("Venezuela Standard Time", "Caracas"),
    ("SA Western Standard Time", "La Paz"),
    ("Pacific SA Standard Time", "Santiago"),
    ("Argentina Standard Time", "Buenos Aires"),
    ("Montevideo Standard Time", "Montevideo"),
    ("Paraguay Standard Time", "Asuncion"),
    ("E. South America Standard Time", "Sao Paulo"),
    ("GMT Standard Time", "London"),
    ("Romance Standard Time", "Paris"),
    ("W. Europe Standard Time", "Berlin"),
    ("Central Europe Standard Time", "Prague"),
    ("GTB Standard Time", "Athens"),
    ("Turkey Standard Time", "Istanbul"),
    ("Israel Standard Time", "Jerusalem"),
    ("Egypt Standard Time", "Cairo"),
    ("South Africa Standard Time", "Johannesburg"),
    ("Russian Standard Time", "Moscow"),
    ("Arabian Standard Time", "Dubai"),
    ("India Standard Time", "New Delhi"),
    ("SE Asia Standard Time", "Bangkok"),
    ("China Standard Time", "Beijing"),
    ("Singapore Standard Time", "Singapore"),
    ("Tokyo Standard Time", "Tokyo"),
    ("Korea Standard Time", "Seoul"),
    ("AUS Eastern Standard Time", "Sydney"),
    ("New Zealand Standard Time", "Auckland"),
];

/// La que se espera primero al escribir un país con varias, además de las de arriba.
const MAIN: [&str; 25] = [
    "Accra",
    "Almaty",
    "Casablanca",
    "Cayenne",
    "Guatemala",
    "Jakarta",
    "Kuala Lumpur",
    "Kyiv",
    "Lagos",
    "Lisbon",
    "Madrid",
    "Nairobi",
    "Nicosia",
    "Noumea",
    "Phoenix",
    "Port Moresby",
    "Quito",
    "Rome",
    "Tashkent",
    "Tijuana",
    "Toronto",
    "Ulaanbaatar",
    "Vladivostok",
    "Whitehorse",
    "Yakutsk",
];
/// El nombre de una ciudad en el idioma de VEIL.
fn city(name: &str) -> &str {
    let own = SPANISH.iter().find(|v| v.0 == name);
    match own {
        Some(v) if crate::lang::spanish() => v.1,
        _ => name,
    }
}
/// La clave de Windows de lo que se guardó, sin el lugar.
pub fn base(value: &str) -> &str {
    value.split('|').next().unwrap_or(value)
}
/// La ciudad que se eligió, o la que todos asocian con esa zona. Nada si no hay ninguna.
pub fn known(value: &str) -> Option<String> {
    let (key, place) = value.split_once('|').unwrap_or((value, ""));
    if !place.is_empty() {
        return Some(city(place).into());
    }
    let own = USUAL.iter().find(|v| v.0 == key)?;
    Some(city(own.1).into())
}
/// Lo que se muestra al lado del reloj: el lugar elegido o el nombre que le da Windows.
pub fn label(value: &str) -> String {
    if value.contains('|') {
        return known(value).unwrap_or_default();
    }
    let all = system::zones().into_iter().find(|z| z.0 == value);
    all.map_or_else(
        || value.into(),
        |z| z.1.split(" · ").next().unwrap_or_default().into(),
    )
}
struct Place {
    key: String,
    /// Como se guarda, en inglés.
    city: String,
    /// Las conocidas, las que dan nombre a una zona y las demás.
    rank: u8,
    /// El país, en español y en inglés.
    land: [String; 2],
    /// Ciudad y país en los dos idiomas, para comparar: «madrid madrid espana spain».
    words: String,
}
type Any = unsafe extern "system" fn() -> isize;
/// Las puertas de ICU que hacen falta.
struct Icu {
    lands: unsafe extern "C" fn() -> *const *const c_char,
    name: unsafe extern "C" fn(*const c_char, *const c_char, *mut u16, i32, *mut i32) -> i32,
    open: unsafe extern "C" fn(i32, *const c_char, *const i32, *mut i32) -> *mut c_void,
    next: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> *const c_char,
    close: unsafe extern "C" fn(*mut c_void),
}
impl Icu {
    fn load() -> Option<Self> {
        unsafe {
            let lib = LoadLibraryExW(
                wide("icu.dll").as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if lib.is_null() {
                return None;
            }
            let door = |name: &CStr| GetProcAddress(lib, name.as_ptr().cast());
            Some(Self {
                lands: std::mem::transmute::<Any, unsafe extern "C" fn() -> *const *const c_char>(
                    door(c"uloc_getISOCountries")?,
                ),
                name: std::mem::transmute::<
                    Any,
                    unsafe extern "C" fn(
                        *const c_char,
                        *const c_char,
                        *mut u16,
                        i32,
                        *mut i32,
                    ) -> i32,
                >(door(c"uloc_getDisplayCountry")?),
                open: std::mem::transmute::<
                    Any,
                    unsafe extern "C" fn(i32, *const c_char, *const i32, *mut i32) -> *mut c_void,
                >(door(c"ucal_openTimeZoneIDEnumeration")?),
                next: std::mem::transmute::<
                    Any,
                    unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> *const c_char,
                >(door(c"uenum_next")?),
                close: std::mem::transmute::<Any, unsafe extern "C" fn(*mut c_void)>(door(
                    c"uenum_close",
                )?),
            })
        }
    }
    /// Los países, con su código de dos letras.
    fn countries(&self) -> Vec<CString> {
        let mut out = vec![];
        unsafe {
            let mut at = (self.lands)();
            while !at.is_null() && !(*at).is_null() {
                out.push(CStr::from_ptr(*at).to_owned());
                at = at.add(1)
            }
        }
        out
    }
    fn land(&self, code: &CStr, tongue: &CStr) -> String {
        let own = CString::new(format!("_{}", code.to_string_lossy())).unwrap_or_default();
        let (mut text, mut error) = ([0u16; 128], 0);
        let n = unsafe {
            (self.name)(
                own.as_ptr(),
                tongue.as_ptr(),
                text.as_mut_ptr(),
                text.len() as i32,
                &mut error,
            )
        };
        match error <= 0 && (1..text.len() as i32).contains(&n) {
            true => String::from_utf16_lossy(&text[..n as usize]),
            false => String::new(),
        }
    }
    /// Las zonas de un país, como «America/Bogota».
    fn zones(&self, code: &CStr) -> Vec<String> {
        /// Solo las que son un lugar, y cada una con un solo nombre.
        const PLACES: i32 = 2;
        let mut out = vec![];
        unsafe {
            let mut error = 0;
            let list = (self.open)(PLACES, code.as_ptr(), null(), &mut error);
            if error > 0 || list.is_null() {
                return out;
            }
            loop {
                let id = (self.next)(list, null_mut(), &mut error);
                if id.is_null() || error > 0 {
                    break;
                }
                out.push(CStr::from_ptr(id).to_string_lossy().into_owned())
            }
            (self.close)(list)
        }
        out
    }
}
/// Estados Unidos anota por separado condados que cambiaron de hora hace cien años.
fn minor(id: &str) -> bool {
    ["/Indiana/", "/Kentucky/", "/North_Dakota/"]
        .iter()
        .any(|part| id.contains(part))
}
/// Se arma una vez, la primera vez que se busca.
fn places() -> &'static [Place] {
    static ALL: OnceLock<Vec<Place>> = OnceLock::new();
    ALL.get_or_init(|| {
        let Some(icu) = Icu::load() else {
            return vec![];
        };
        let keys: HashSet<String> = system::zones().into_iter().map(|z| z.0).collect();
        let mut of: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut out = vec![];
        for code in icu.countries() {
            let mut land = [icu.land(&code, c"es"), icu.land(&code, c"en")];
            // Al que no le sabe el nombre, ICU lo devuelve con su código.
            if code.to_bytes() == b"EH" {
                land = ["Sáhara Occidental", "Western Sahara"].map(Into::into)
            }
            let own = icu.zones(&code).into_iter().filter(|id| !minor(id));
            let own = own.map(|id| {
                let today = TODAY.iter().find(|v| v.0 == id).map(|v| v.1.to_owned());
                let name = id.rsplit('/').next().unwrap_or(&id).replace('_', " ");
                (id, today.unwrap_or(name), 1)
            });
            let code = code.to_string_lossy();
            let more = MORE.iter().filter(|v| v.1 == code);
            let more = more.map(|v| (v.0.to_owned(), v.2.to_owned(), 2));
            for (id, city, rank) in own.chain(more).collect::<Vec<_>>() {
                let key = of
                    .entry(id)
                    .or_insert_with_key(|id| crate::agenda::zone::windows(id));
                // Un Windows sin actualizar puede no tener todas las zonas que conoce ICU.
                let Some(key) = key.clone().filter(|k| keys.contains(k)) else {
                    continue;
                };
                let spanish = SPANISH.iter().find(|v| v.0 == city).map_or("", |v| v.1);
                let words = fold(&format!("{city} {spanish} {} {}", land[0], land[1]));
                let land = land.clone();
                let known = USUAL.iter().any(|v| v.1 == city) || MAIN.contains(&&*city);
                out.push(Place {
                    key,
                    rank: if known { 0 } else { rank },
                    city,
                    land,
                    words,
                })
            }
        }
        out
    })
}
/// «+2», «utc-5», «gmt+5:30»: minutos de diferencia con la hora universal.
fn offset(query: &str) -> Option<i32> {
    let text = query.replace(' ', "").replace(['−', '–'], "-");
    let text = query_offset(&text)?;
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+')?),
    };
    let (h, m) = rest.split_once([':', '.']).unwrap_or((rest, "0"));
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    (h <= 14 && m < 60).then_some(sign * (h * 60 + m))
}
fn query_offset(text: &str) -> Option<&str> {
    let text = text
        .strip_prefix("utc")
        .or(text.strip_prefix("gmt"))
        .unwrap_or(text);
    text.starts_with(['+', '-']).then_some(text)
}
/// Una fila para elegir: lo que se guarda, el nombre y la hora que es allá.
pub struct Found {
    pub value: String,
    pub name: String,
}
pub fn hour(value: &str) -> String {
    system::zone_time(value).map_or(String::new(), |(h, m)| format!("{h:02}:{m:02}"))
}
impl Place {
    /// «Madrid, España», o «Singapur» si la ciudad es el país.
    fn name(&self) -> String {
        let (own, land) = (
            city(&self.city),
            &self.land[usize::from(!crate::lang::spanish())],
        );
        match land.is_empty() || fold(own) == fold(land) {
            true => own.to_owned(),
            false => format!("{own}, {land}"),
        }
    }
    fn row(&self) -> Found {
        Found {
            value: format!("{}|{}", self.key, self.city),
            name: self.name(),
        }
    }
}
/// Las ciudades más conocidas de estas zonas, de oeste a este. De una zona sin ninguna conocida, la
/// que le da nombre; y si no hay, como la llama Windows.
fn cities(all: Vec<(String, String)>) -> Vec<Found> {
    let mut out = vec![];
    for (key, name) in all {
        let shift = system::zone_shifts(&key)[0];
        let own: Vec<_> = places()
            .iter()
            .filter(|p| p.key == key && key != "UTC")
            .collect();
        let mut rows: Vec<_> = own.iter().filter(|p| p.rank == 0).collect();
        if rows.is_empty() {
            rows.extend(own.iter().min_by_key(|p| p.rank))
        }
        if rows.is_empty() {
            out.push((shift, Found { value: key, name }));
            continue;
        }
        out.extend(rows.into_iter().map(|p| (shift, p.row())))
    }
    out.sort_by_cached_key(|(shift, f)| (*shift, fold(&f.name)));
    out.into_iter().map(|v| v.1).collect()
}
/// Lo que coincide con lo escrito. Sin nada escrito, una ciudad o más de cada zona.
pub fn find(text: &str) -> Vec<Found> {
    let row = |value: String, name: String| Found { value, name };
    let query = fold(text.trim());
    let all = system::zones();
    if query.is_empty() {
        return cities(all);
    }
    if let Some(minutes) = offset(&query) {
        let same = all
            .into_iter()
            .filter(|z| system::zone_shifts(&z.0).contains(&minutes));
        return cities(same.collect());
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let tongue = usize::from(!crate::lang::spanish());
    let mut out: Vec<_> = places()
        .iter()
        .filter(|p| words.iter().all(|w| p.words.contains(w)))
        .map(|p| {
            let (own, land) = (city(&p.city), &p.land[tongue]);
            // Primero lo que se llama así, después lo que empieza así: la ciudad y el país.
            let starts = |s: &str| !fold(s).starts_with(&query);
            let whole = [own, &p.city, land].iter().any(|s| fold(s) == query);
            let order = (
                !whole,
                starts(own) && starts(&p.city),
                starts(land),
                p.rank,
                fold(own),
            );
            (order, p.row())
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out: Vec<_> = out.into_iter().map(|v| v.1).collect();
    out.dedup_by(|a, b| a.name == b.name);
    // Y las de Windows, por quien las conozca por su nombre.
    let own = all.into_iter().filter(|(key, name)| {
        let text = fold(&format!("{name} {key}"));
        words.iter().all(|w| text.contains(w))
    });
    out.extend(own.map(|(key, name)| row(key, name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn keys(text: &str) -> Vec<String> {
        find(text).into_iter().map(|f| f.value).collect()
    }
    #[test]
    fn by_country_city_or_offset() {
        let start = std::time::Instant::now();
        let first = |text: &str| keys(text).first().cloned().unwrap_or_default();
        for (text, value) in [
            ("bogota", "SA Pacific Standard Time|Bogota"),
            ("Bogotá", "SA Pacific Standard Time|Bogota"),
            ("lima", "SA Pacific Standard Time|Lima"),
            ("madrid", "Romance Standard Time|Madrid"),
            ("barcelona", "Romance Standard Time|Barcelona"),
            ("Nueva York", "Eastern Standard Time|New York"),
            ("new york", "Eastern Standard Time|New York"),
            ("miami", "Eastern Standard Time|Miami"),
            ("tokio", "Tokyo Standard Time|Tokyo"),
            ("la habana", "Cuba Standard Time|Havana"),
            ("buenos aires", "Argentina Standard Time|Buenos Aires"),
            ("nueva delhi", "India Standard Time|New Delhi"),
            ("pekin", "China Standard Time|Beijing"),
            // De un país, primero la que se espera.
            ("perú", "SA Pacific Standard Time|Lima"),
            ("colombia", "SA Pacific Standard Time|Bogota"),
            ("españa", "Romance Standard Time|Madrid"),
            ("portugal", "GMT Standard Time|Lisbon"),
            ("india", "India Standard Time|New Delhi"),
            ("italy", "W. Europe Standard Time|Rome"),
        ] {
            assert_eq!(first(text), value, "{text}")
        }
        println!(
            "Las búsquedas: {:?}, {} lugares",
            start.elapsed(),
            places().len()
        );
        // El país, en cualquiera de los dos idiomas.
        for (text, key) in [
            ("colombia", "SA Pacific Standard Time"),
            ("españa", "Romance Standard Time"),
            ("espana", "Romance Standard Time"),
            ("spain", "Romance Standard Time"),
            ("cuba", "Cuba Standard Time"),
            ("mexico", "Central Standard Time (Mexico)"),
            ("estados unidos", "Eastern Standard Time"),
            ("united states", "Pacific Standard Time"),
            ("alemania", "W. Europe Standard Time"),
            ("japon", "Tokyo Standard Time"),
        ] {
            assert!(keys(text).iter().any(|v| base(v) == key), "{text}")
        }
        // La diferencia, escrita como salga.
        for text in ["-5", "−5", "utc-5", "UTC −5", "gmt-5:00"] {
            let found = keys(text);
            assert!(
                found.iter().any(|v| v == "SA Pacific Standard Time|Bogota"),
                "{text}"
            );
            assert!(
                !found.iter().any(|v| base(v) == "Tokyo Standard Time"),
                "{text}"
            );
        }
        assert!(keys("+5:30")
            .iter()
            .any(|v| base(v) == "India Standard Time"));
        assert!(keys("zzzz").is_empty() && keys("+99").is_empty());
        // Sin escribir nada están todas las zonas, de oeste a este.
        let list = find("");
        let shown: HashSet<_> = list.iter().map(|f| base(&f.value).to_owned()).collect();
        assert_eq!(shown.len(), system::zones().len());
        let shifts: Vec<_> = list
            .iter()
            .map(|f| system::zone_shifts(base(&f.value))[0])
            .collect();
        assert!(shifts.is_sorted());
        for f in &list {
            println!("{} {} [{}]", hour(&f.value), f.name, f.value)
        }
    }
    #[test]
    fn what_is_chosen_can_be_read() {
        for text in ["colombia", "italia", "india", "chile", "japan"] {
            let found = find(text);
            assert!(!found.is_empty(), "{text}");
            for f in found {
                assert!(system::zone_time(&f.value).is_some(), "{}", f.value);
                assert!(!label(&f.value).is_empty() && hour(&f.value).len() == 5);
            }
        }
        assert_eq!(base("UTC"), "UTC");
        assert_eq!(
            base("SA Pacific Standard Time|Lima"),
            "SA Pacific Standard Time"
        );
        assert_eq!(known("SA Pacific Standard Time|Lima").unwrap(), "Lima");
        assert!(known("SA Pacific Standard Time")
            .unwrap()
            .starts_with("Bogot"));
        assert!(known("UTC").is_none() && !label("UTC").is_empty());
    }
    #[test]
    fn the_lists_agree() {
        let keys: HashSet<_> = system::zones().into_iter().map(|z| z.0).collect();
        for (key, _) in USUAL {
            assert!(keys.contains(key), "{key}")
        }
        // Cada ciudad agregada a mano usa una zona que ICU conoce en ese país.
        let icu = Icu::load().unwrap();
        for (id, code, city) in MORE {
            let own = icu.zones(&CString::new(code).unwrap());
            assert!(
                own.iter().any(|v| v == id),
                "{city}: {id} no está en {code}"
            )
        }
        assert!(SPANISH.windows(2).all(|v| v[0].0 < v[1].0), "sin orden");
    }
}
