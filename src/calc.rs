//! Calculadora y conversor del buscador. Analizador propio: nunca ejecuta lo escrito.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Falta o sobra algo.
    Unclear,
    /// División por cero, raíz negativa o un número que no entra.
    Impossible,
}
type Value = Result<f64, Fault>;
/// Paréntesis anidados que se aceptan: más que cualquiera y menos que la pila.
const DEEP: usize = 40;

struct Reader<'a> {
    rest: &'a [char],
    depth: usize,
    /// Operaciones hechas: un número solo no es una cuenta.
    steps: usize,
}
impl Reader<'_> {
    fn space(&mut self) {
        while self.rest.first().is_some_and(|c| c.is_whitespace()) {
            self.rest = &self.rest[1..]
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.space();
        self.rest.first().copied()
    }
    fn take(&mut self, options: &[char]) -> Option<char> {
        let c = self.peek().filter(|c| options.contains(c))?;
        self.rest = &self.rest[1..];
        Some(c)
    }
    fn word(&mut self) -> String {
        self.space();
        let n = self.rest.iter().take_while(|c| c.is_alphabetic()).count();
        let (word, rest) = self.rest.split_at(n);
        self.rest = rest;
        crate::rank::fold(&word.iter().collect::<String>())
    }
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Fault>) -> Result<T, Fault> {
        self.depth += 1;
        if self.depth > DEEP {
            return Err(Fault::Unclear);
        }
        let v = f(self);
        self.depth -= 1;
        v
    }
    fn sum(&mut self) -> Value {
        let (mut total, _) = self.product()?;
        while let Some(sign) = self.take(&['+', '-', '−']) {
            self.steps += 1;
            let (v, percent) = self.product()?;
            // Como se usa a mano: 200 + 10 % es 220.
            let v = if percent { total * v } else { v };
            total = finite(if sign == '+' { total + v } else { total - v })?
        }
        Ok(total)
    }
    /// El segundo valor dice si fue solo un porcentaje.
    fn product(&mut self) -> Result<(f64, bool), Fault> {
        let (mut total, mut percent) = self.sign()?;
        loop {
            let by = match self.take(&['*', '/', '×', '÷', '·']) {
                Some(c) => c,
                // «2pi» y «2(3)» multiplican.
                None if self.peek().is_some_and(|c| c == '(' || c.is_alphabetic()) => '*',
                None => return Ok((total, percent)),
            };
            self.steps += 1;
            let (v, _) = self.sign()?;
            percent = false;
            if matches!(by, '/' | '÷') {
                if v == 0. {
                    return Err(Fault::Impossible);
                }
                total = finite(total / v)?
            } else {
                total = finite(total * v)?
            }
        }
    }
    fn sign(&mut self) -> Result<(f64, bool), Fault> {
        match self.take(&['+', '-', '−']) {
            // −3^2 es −9: la potencia va antes que el signo.
            Some('+') => self.nested(Self::sign),
            Some(_) => self.nested(Self::sign).map(|(v, p)| (-v, p)),
            None => self.power(),
        }
    }
    fn power(&mut self) -> Result<(f64, bool), Fault> {
        let (base, percent) = self.suffix()?;
        if self.take(&['^']).is_none() {
            return Ok((base, percent));
        }
        self.steps += 1;
        let (by, _) = self.nested(Self::sign)?;
        Ok((finite(base.powf(by))?, false))
    }
    fn suffix(&mut self) -> Result<(f64, bool), Fault> {
        let mut v = self.atom()?;
        let mut percent = false;
        while let Some(c) = self.take(&['%', '°']) {
            self.steps += 1;
            percent = c == '%';
            v = if percent { v / 100. } else { v.to_radians() }
        }
        Ok((v, percent))
    }
    fn atom(&mut self) -> Value {
        let first = self.peek().ok_or(Fault::Unclear)?;
        if first.is_ascii_digit() || matches!(first, '.' | ',') {
            return self.number();
        }
        if self.take(&['(']).is_some() {
            let v = self.nested(Self::sum)?;
            return self.take(&[')']).map(|_| v).ok_or(Fault::Unclear);
        }
        if self.take(&['√']).is_some() {
            self.steps += 1;
            return root(self.nested(Self::suffix)?.0);
        }
        if self.take(&['π']).is_some() {
            return Ok(std::f64::consts::PI);
        }
        let name = self.word();
        let f: fn(f64) -> f64 = match name.as_str() {
            "pi" => return Ok(std::f64::consts::PI),
            "e" => return Ok(std::f64::consts::E),
            "raiz" | "sqrt" => f64::sqrt,
            "sen" | "sin" => f64::sin,
            "cos" => f64::cos,
            "tan" => f64::tan,
            "ln" => f64::ln,
            "log" => f64::log10,
            "abs" => f64::abs,
            _ => return Err(Fault::Unclear),
        };
        self.steps += 1;
        if self.peek() != Some('(') {
            return Err(Fault::Unclear);
        }
        let v = f(self.nested(Self::atom)?);
        // sen(pi) da 0,00000000000000012: es cero.
        finite(if v.abs() < 1e-14 { 0. } else { v })
    }
    fn number(&mut self) -> Value {
        let dot = |c: &char| matches!(c, '.' | ',');
        let n = self
            .rest
            .iter()
            .take_while(|c| c.is_ascii_digit() || dot(c))
            .count();
        let (text, rest) = self.rest.split_at(n);
        let mut points: Vec<usize> = (0..n).filter(|&i| dot(&text[i])).collect();
        // En inglés la coma separa miles: 1,000 es mil y 1,5 sigue siendo uno y medio.
        let ends = points.iter().skip(1).copied().chain([n]);
        let thousands = !crate::lang::spanish()
            && points.first().is_some_and(|&i| (1..4).contains(&i))
            && points
                .iter()
                .zip(ends)
                .all(|(&i, end)| text[i] == ',' && end - i == 4);
        let decimal = if thousands { None } else { points.pop() };
        // Con dos signos distintos el último es el decimal: 1.234,56.
        if points
            .iter()
            .any(|&i| decimal.is_some_and(|d| text[i] == text[d]) || points[0] == 0)
        {
            return Err(Fault::Unclear);
        }
        self.rest = rest;
        let plain: String = text
            .iter()
            .enumerate()
            .filter(|(i, _)| !points.contains(i))
            .map(|(i, c)| if Some(i) == decimal { '.' } else { *c })
            .collect();
        finite(plain.parse().map_err(|_| Fault::Unclear)?)
    }
}
fn finite(v: f64) -> Value {
    v.is_finite().then_some(v).ok_or(Fault::Impossible)
}
fn root(v: f64) -> Value {
    finite(v.sqrt())
}
/// El valor y cuántas operaciones tuvo.
fn evaluate(text: &str) -> Result<(f64, usize), Fault> {
    let chars: Vec<char> = text.chars().collect();
    let mut r = Reader {
        rest: &chars,
        depth: 0,
        steps: 0,
    };
    let v = r.sum()?;
    if r.peek().is_some() {
        return Err(Fault::Unclear);
    }
    Ok((v, r.steps))
}

/// Magnitud, nombres y cuánto vale cada unidad en la primera de su grupo.
const UNITS: [(u8, &[&str], f64); 30] = [
    (0, &["m", "metro", "metros", "meter", "meters"], 1.),
    (0, &["mm", "milimetros", "millimeters"], 0.001),
    (0, &["cm", "centimetros", "centimeters"], 0.01),
    (0, &["km", "kilometros", "kilometers"], 1000.),
    (
        0,
        &["in", "pulgada", "pulgadas", "inch", "inches", "\""],
        0.0254,
    ),
    (0, &["ft", "pie", "pies", "foot", "feet"], 0.3048),
    (0, &["yd", "yarda", "yardas", "yard", "yards"], 0.9144),
    (0, &["mi", "milla", "millas", "mile", "miles"], 1609.344),
    (1, &["g", "gramo", "gramos", "gram", "grams"], 1.),
    (1, &["mg", "miligramos", "milligrams"], 0.001),
    (1, &["kg", "kilo", "kilos", "kilogram", "kilograms"], 1000.),
    (1, &["t", "tonelada", "toneladas", "tonne", "tonnes"], 1e6),
    (1, &["oz", "onza", "onzas", "ounce", "ounces"], 28.349523125),
    (
        1,
        &["lb", "libra", "libras", "pound", "pounds", "lbs"],
        453.59237,
    ),
    (2, &["c", "°c", "celsius"], 0.),
    (2, &["f", "°f", "fahrenheit"], 1.),
    (2, &["k", "kelvin"], 2.),
    (3, &["b", "byte", "bytes"], 1.),
    (3, &["kb"], 1e3),
    (3, &["mb"], 1e6),
    (3, &["gb"], 1e9),
    (3, &["tb"], 1e12),
    (3, &["kib"], 1024.),
    (3, &["mib"], 1048576.),
    (3, &["gib"], 1073741824.),
    (3, &["tib"], 1099511627776.),
    (3, &["mbit", "megabit", "megabits"], 125e3),
    (3, &["gbit", "gigabit", "gigabits"], 125e6),
    (0, &["nm", "millas nauticas", "nautical miles"], 1852.),
    (0, &["ua", "au"], 149597870700.),
];
fn unit(name: &str) -> Option<(u8, f64, &'static str)> {
    let found = UNITS.iter().find(|u| u.1.contains(&name.trim()))?;
    Some((found.0, found.2, found.1[0]))
}
fn convert(text: &str) -> Option<Result<String, Fault>> {
    let folded = crate::rank::fold(text);
    let (left, to) = [" a ", " en ", " to ", " in "]
        .iter()
        .find_map(|word| folded.rsplit_once(word))?;
    let (to, by, name) = unit(to)?;
    // La unidad de origen es lo último de la izquierda que no es número.
    let cut = left
        .char_indices()
        .rev()
        .take_while(|(_, c)| !c.is_ascii_digit() && *c != ')')
        .last()?
        .0;
    let (from, of, _) = unit(&left[cut..])?;
    if from != to {
        return None;
    }
    let v = match evaluate(&left[..cut]) {
        Ok(v) => v.0,
        Err(e) => return Some(Err(e)),
    };
    let v = if from == 2 {
        let kelvin = match of as u8 {
            0 => v + 273.15,
            1 => (v - 32.) / 1.8 + 273.15,
            _ => v,
        };
        if kelvin < -1e-9 {
            return Some(Err(Fault::Impossible));
        }
        match by as u8 {
            0 => kelvin - 273.15,
            1 => (kelvin - 273.15) * 1.8 + 32.,
            _ => kelvin,
        }
    } else {
        v * of / by
    };
    let name = match name {
        "c" => "°C".into(),
        "f" => "°F".into(),
        "k" => "K".into(),
        "b" => "bytes".into(),
        // MB y MiB, pero mbit.
        name if to == 3 && !name.ends_with("bit") => name.to_uppercase().replace('I', "i"),
        name => name.to_owned(),
    };
    Some(finite(v).map(|v| format!("{} {name}", show(v))))
}
/// Doce cifras, coma decimal y sin ceros de más.
fn show(v: f64) -> String {
    if v == 0. {
        return "0".into();
    }
    let size = v.abs().log10().floor() as i32;
    let trim = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s
        }
    };
    let text = if (-7..15).contains(&size) {
        trim(format!("{v:.*}", (11 - size).clamp(0, 15) as usize))
    } else {
        let short = v / 10f64.powi(size);
        format!("{} × 10^{size}", trim(format!("{short:.9}")))
    };
    crate::lang::decimal(text)
}
/// Resultado de una cuenta pedida con «=».
pub fn answer(text: &str) -> Result<String, Fault> {
    convert(text).unwrap_or_else(|| evaluate(text).map(|v| show(v.0)))
}
/// Si el texto entero es una cuenta, su resultado. Un número o una palabra no lo son.
pub fn guess(text: &str) -> Option<String> {
    if !text.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    match convert(text) {
        Some(v) => v.ok(),
        None => evaluate(text).ok().filter(|v| v.1 > 0).map(|v| show(v.0)),
    }
}
#[test]
fn english_numbers() {
    crate::lang::set("en");
    for (text, expected) in [
        ("1,000 * 2", "2000"),
        ("1,234,567.5 + 0", "1234567.5"),
        ("1,5 + 1", "2.5"),
        ("1/4", "0.25"),
        ("1,000 meters in km", "1 km"),
        ("5 feet to inches", "60 in"),
        ("20 c to f", "68 °F"),
    ] {
        assert_eq!(answer(text).as_deref(), Ok(expected), "{text}");
    }
}
#[test]
fn sums() {
    for (text, expected) in [
        ("2+2*2", "6"),
        ("-3^2", "-9"),
        ("(-3)^2", "9"),
        ("0,1+0,2", "0,3"),
        ("0.1 + 0.2", "0,3"),
        ("50%", "0,5"),
        ("200 + 10%", "220"),
        ("200 - 10%", "180"),
        ("200 * 10%", "20"),
        ("12*8", "96"),
        ("7/2", "3,5"),
        ("1/3", "0,333333333333"),
        ("2^3^2", "512"),
        ("2^-1", "0,5"),
        ("(1+2)*(3+4)", "21"),
        ("2(3+4)", "14"),
        ("2pi", "6,28318530718"),
        ("raiz(16)", "4"),
        ("raíz(2)", "1,41421356237"),
        ("√9 + 1", "4"),
        ("sen(pi)", "0"),
        ("sen(30°)", "0,5"),
        ("cos(0)", "1"),
        ("ln(e)", "1"),
        ("log(1000)", "3"),
        ("1.234,56 + 1", "1235,56"),
        ("10 ÷ 4", "2,5"),
        ("6 × 7", "42"),
        ("1e", "2,71828182846"),
        ("999999*999999", "999998000001"),
        ("2^100", "1,2676506 × 10^30"),
        ("--5", "5"),
        ("10 km a mi", "6,21371192237 mi"),
        ("5 kg en lb", "11,0231131092 lb"),
        ("100 f a c", "37,7777777778 °C"),
        ("0 c a k", "273,15 K"),
        ("2 gb a mb", "2000 MB"),
        ("1 gib a mib", "1024 MiB"),
        ("100 mbit a mb", "12,5 MB"),
        ("(2+3) m a cm", "500 cm"),
    ] {
        assert_eq!(answer(text).as_deref(), Ok(expected), "{text}");
    }
    for text in [
        "1/0",
        "0/0",
        "raiz(-1)",
        "ln(0)",
        "10^400",
        "9^9^9",
        "-300 c a k",
    ] {
        assert_eq!(answer(text), Err(Fault::Impossible), "{text}");
    }
    let deep = "(".repeat(5000);
    for text in [
        "",
        "2+",
        "(1+2",
        "1+2)",
        "hola",
        "2 2",
        "1,2,3",
        "sen 5",
        "'; borrar \"todo\"",
        "5 kg a km",
        &deep,
        &"-".repeat(5000),
    ] {
        assert_eq!(answer(text), Err(Fault::Unclear), "{text}");
    }
}
#[test]
fn plain_text_is_not_a_sum() {
    for text in [
        "2024",
        "pi",
        "e",
        "7-zip",
        "excel 2016",
        "3 a",
        "c++",
        "10 a",
    ] {
        assert_eq!(guess(text), None, "{text}");
    }
    assert_eq!(guess("12*8").as_deref(), Some("96"));
    assert_eq!(guess("3 km a m").as_deref(), Some("3000 m"));
}
