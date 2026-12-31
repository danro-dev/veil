//! Personalización → Isla.
use super::{
    settings::{Field, Kind, Row},
    *,
};
use crate::island::{blocks, colors, rests, tells, Do, Part};
use crate::lang::pick;

type Named = [(&'static str, &'static str)];
impl Panel {
    pub(super) fn island_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        let o = &c.island;
        let set = |label: &str, key: &'static str, now: &str, items: &Named| {
            let items = items.iter();
            let items = items.map(|(v, name)| (*name, Action::Set(key, v), now == *v));
            Row::new(label, key, Kind::Choice(items.collect()))
        };
        let many = |label: &str, key, part: Part, own: &[String], items: &Named| {
            let items = items.iter().map(|(v, name)| {
                let on = own.iter().any(|o| o == v);
                ((*name).to_owned(), Action::Island(Do::Flip(part, v)), on)
            });
            Row::new(label, key, Kind::Names(items.collect()))
        };
        let run = |what| Action::Island(what);
        let mut rows = vec![
            Row::toggle(Toggle::Island, c).words(tr!("notch arriba avisos")),
            Row::title(tr!("Forma")),
            set(
                tr!("Estilo"),
                "island.style",
                &o.style,
                &[
                    ("notch", tr!("Muesca")),
                    ("pill", tr!("Píldora")),
                ],
            )
            .words(tr!("notch flotante forma")),
            set("Color", "island.color", &o.color, &colors())
                .words(tr!("notch negro transparente cristal barra"))
                .unless(t.contrast, tr!("Windows usa contraste alto")),
            Row::knob(Knob::IslandTint)
                .words(tr!("transparencia notch transparente cristal"))
                .unless(o.color == "bar", tr!("Sigue a la barra"))
                .unless(t.contrast, tr!("Windows usa contraste alto"))
                .unless(!c.blur, tr!("Encendé el desenfoque"))
                .unless(!t.glass, tr!("Windows apagó la transparencia")),
            set(
                tr!("Tamaño en reposo"),
                "island.size",
                &o.size,
                &[
                    ("small", pick("Chica", "Small")),
                    ("normal", pick("Normal", "Normal")),
                    ("large", pick("Grande", "Large")),
                ],
            ),
            set(
                tr!("Pantalla"),
                "island.screen",
                &o.screen,
                &[
                    ("main", pick("La principal", "Main")),
                    ("pointer", tr!("Donde está el puntero")),
                ],
            )
            .words(tr!("monitor varias pantallas")),
            set(
                tr!("Se abre"),
                "island.open",
                &o.open,
                &[
                    ("click", tr!("Con un clic")),
                    ("hover", tr!("Al dejar el puntero")),
                ],
            ),
            Row::new(tr!("Atajo de la isla"), "", Kind::Key("isla.abrir")),
            Row::title(tr!("En reposo")),
            many(tr!("Muestra"), "island.rest", Part::Rest, &o.rest, &rests())
                .words(tr!("música temporizador evento micrófono cámara")),
            Row::toggle(Toggle::IslandHide, c).words(tr!("ocultar vacía")),
            Row::title(tr!("Avisos")),
            many(tr!("Avisa"), "island.tell", Part::Tell, &o.tell, &tells())
                .words(tr!("batería auriculares canción copiado")),
            Row::note(
                tr!("Los de Windows llegan si «Mostrar avisos en VEIL» está encendido, en Controles."),
                1,
            ),
            Row::toggle(Toggle::IslandOsd, c).words(tr!("indicador volumen brillo")),
            Row::new(
                tr!("Se queda"),
                "island.stay",
                Kind::Choice(
                    [(3, "3 s"), (4, "4 s"), (6, "6 s"), (10, "10 s")]
                        .map(|(n, name)| (name, run(Do::Stay(n)), o.stay == n))
                        .into(),
                ),
            )
            .words(tr!("segundos duración")),
            Row::toggle(Toggle::IslandSound, c),
            Row::button(tr!("Ver cómo avisa"), tr!("Probar"), run(Do::Try)),
            Row::title(tr!("No molestar")),
            Row::toggle(Toggle::IslandSilent, c).words(tr!("silencio pausar avisos")),
            Row::toggle(Toggle::IslandHours, c).words(tr!("noche silencio")),
        ];
        if o.hours {
            rows.push(Row::new(
                tr!("Callada desde"),
                "island.from",
                Kind::Input(Field::IslandFrom),
            ));
            rows.push(Row::new(
                tr!("Callada hasta"),
                "island.to",
                Kind::Input(Field::IslandTo),
            ))
        }
        rows.push(Row::note(
            tr!("Mientras tanto los avisos van a la bandeja de la isla sin desplegarse."),
            1,
        ));
        rows.extend(o.mute.iter().enumerate().map(|(i, name)| {
            let label = say!("{name} no avisa", "{name} is muted");
            Row::button(&label, tr!("Volver a avisar"), run(Do::Unmute(i)))
        }));
        rows.push(Row::title(tr!("Solapa Ahora")));
        rows.push(
            many(
                tr!("Bloques"),
                "island.board",
                Part::Board,
                &o.board,
                &blocks(),
            )
            .words(tr!("tablero música clima acciones")),
        );
        let off = !o.on;
        rows.into_iter()
            .map(|r| {
                let own = r.keys == ["island.on"];
                r.unless(off && !own, tr!("Encendé la isla"))
            })
            .collect()
    }
}
