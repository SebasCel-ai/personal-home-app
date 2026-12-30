//! Crea una base con los mismos datos de ejemplo del diseño, en la ruta de
//! MOON_DB. Se niega a tocar un archivo que ya existe.
//!
//! El día es el del diseño, lunes 28 de diciembre de 2026 a las 10:37, salvo
//! que MOON_AHORA diga otro. Con la misma variable, la app se abre en ese día.

use std::{error::Error, path::PathBuf};

use chrono::{Days, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use nucleo::{
    Almacen, Detalles, DiasSemana, Estado, Fecha, Friccion, Id, Momento, Resultado,
    elementos::reglas,
};

const AHORA: &str = "2026-12-28T10:37";

const CACHE: &str = "Guardar cerca lo que se consulta mucho. Se gana velocidad y se acepta que el dato pueda estar viejo un rato.

- [x] Leer cache-aside
- [x] Dibujar la ruta cuando el dato está
- [ ] Dibujar la ruta cuando no está
- [ ] Marcar dónde vence";

const MVP: &str = "Que se pueda usar un día completo sin abrir otra app.

## Pantallas

- [x] Pantalla Home
- [ ] Pantalla Tareas
- [ ] Pantalla Notas

## Para no distraerme

- [ ] Bloqueo";

const EJERCICIOS: &str = "Rehacerlos sin mirar la solución.

- [x] Ejercicio 4
- [x] Ejercicio 7
- [ ] Ejercicio 9
- [ ] Ejercicio 12
- [ ] Ejercicio 15
- [ ] Ejercicio 18";

const EVENT_LOOP: &str = "JavaScript hace ==una sola cosa a la vez==. El event loop es quien decide qué sigue cuando esa cosa termina.

## Cómo decide

1. Vacía la pila: corre todo lo que ya empezó.
2. Atiende **todas** las microtareas, como las promesas.
3. Toma *una* tarea, como un `setTimeout`, y vuelve a empezar.

## Ejemplo

```js
console.log('uno')
setTimeout(() => console.log('cuatro'), 0)
Promise.resolve().then(() => console.log('tres'))
console.log('dos') // esto va antes que las promesas
```

> Un `setTimeout` de 0 no corre ya: corre cuando le toca.

## Qué va en cada cola

| Cola | Quién entra | Cuándo |
| --- | --- | --- |
| Microtareas | Promesas | Antes de seguir |
| Tareas | `setTimeout`, clics | Una por vuelta |

## Me falta

- [x] Entender las promesas
- [ ] Probar qué pasa si una microtarea crea otra
- [ ] Ver cómo cambia en Node";

const PROMESAS: &str = "Una promesa es ==un valor que todavía no llega==.

## Estados

- Pendiente
- Cumplida
- Rechazada

`async` y `await` son la misma promesa, escrita como si fuera código normal.";

const CLOSURES: &str = "Una función que ==recuerda dónde nació==.

```js
const contador = () => {
  let n = 0
  return () => ++n
}
```";

const CONCEPTOS: &str = "Lo que hay que saber antes de seguir.

- Closures
- Promesas
- Event loop";

const LRU: &str = "Cuando no cabe más, ==sale lo que lleva más tiempo sin usarse==.

```python
from functools import lru_cache

@lru_cache(maxsize=128)
def precio(id):
    return consulta(id)
```";

const REGALOS: &str = "Para no pensarlo a última hora.

- [ ] Una taza
- [ ] Un libro de cocina";

const MUDANZA: &str = "Hablar con Leo por el camión. Empacar primero lo que no uso.

- [ ] Conseguir cajas
- [ ] Empacar los libros
- [ ] Separar la ropa";

/// El almacén y el momento que se está contando.
struct Datos {
    almacen: Almacen,
    hoy: NaiveDate,
    ahora: Momento,
}

impl Datos {
    fn dia(&self, desde_hoy: i64) -> NaiveDate {
        self.hoy + TimeDelta::days(desde_hoy)
    }

    /// Los días son relativos a hoy. Sin inicio es una entrega.
    fn fecha(&self, inicio: Option<i64>, fin: i64) -> Fecha {
        match inicio {
            Some(inicio) => Fecha::rango(self.dia(inicio), self.dia(fin)),
            None => Fecha::Entrega(self.dia(fin)),
        }
    }

    /// Un segundo después, para que todo conserve el orden en que se creó.
    fn sigue(&mut self) -> Momento {
        self.ahora.utc += TimeDelta::seconds(1);
        self.ahora
    }

    fn tarea(&mut self, titulo: &str, detalles: Detalles, texto: &str) -> Resultado<Id> {
        let ahora = self.sigue();
        let (id, _) = self.almacen.crear_tarea(titulo, detalles, &ahora)?;
        if !texto.is_empty() {
            self.almacen.guardar_texto(id, texto, &ahora)?;
        }
        Ok(id)
    }

    fn hecha(&mut self, titulo: &str, dia: i64, proyecto: Id) -> Resultado<Id> {
        let detalles = Detalles {
            proyecto: Some(proyecto),
            fecha: self.fecha(None, dia),
            ..Detalles::default()
        };
        let id = self.tarea(titulo, detalles, "")?;
        let cuando = momento(self.dia(dia).and_time(NaiveTime::MIN) + TimeDelta::hours(9));
        self.almacen.cambiar_estado(id, Estado::Hecha, &cuando)?;
        Ok(id)
    }

    fn subtareas(&mut self, madre: Id, titulos: &[&str]) -> Resultado<()> {
        for titulo in titulos {
            let ahora = self.sigue();
            self.almacen.crear_subtarea(madre, titulo, &ahora)?;
        }
        Ok(())
    }

    fn sub(&self, madre: Id, titulo: &str) -> Resultado<Id> {
        let elementos = self.almacen.elementos()?;
        let suyas = reglas::subtareas(&elementos, madre);
        let una = suyas.iter().find(|e| e.titulo == titulo);
        Ok(una.expect("la subtarea existe").id)
    }

    fn friccion(&mut self, id: Id, friccion: Friccion) -> Resultado<()> {
        let ahora = self.sigue();
        self.almacen.poner_friccion(id, Some(friccion), &ahora)?;
        Ok(())
    }

    fn entrega(&mut self, id: Id, dia: i64) -> Resultado<()> {
        let (fecha, ahora) = (self.fecha(None, dia), self.sigue());
        self.almacen.poner_fecha(id, fecha, &ahora)?;
        Ok(())
    }

    /// Una nota creada hace esos días.
    fn nota(
        &mut self,
        titulo: &str,
        hace: i64,
        carpeta: Option<Id>,
        proyecto: Option<Id>,
        texto: &str,
    ) -> Resultado<()> {
        let mut cuando = self.sigue();
        cuando.utc -= TimeDelta::days(hace);
        let (id, _) = self
            .almacen
            .crear_nota(titulo, carpeta, proyecto, &cuando)?;
        self.almacen.guardar_texto(id, texto, &cuando)
    }

    /// Un pomodoro completo de 25 minutos.
    fn pomodoro(&mut self, dia: i64, minuto: i64, tareas: &[Id]) -> Resultado<()> {
        let inicio = self.dia(dia).and_time(NaiveTime::MIN) + TimeDelta::minutes(minuto);
        self.almacen
            .empezar_pomodoro(25, tareas, &momento(inicio))?;
        let fin = momento(inicio + TimeDelta::minutes(25));
        self.almacen.avanzar_pomodoro(&fin)?;
        self.almacen.terminar_pomodoro(&fin)
    }
}

fn momento(local: NaiveDateTime) -> Momento {
    Momento::desde(local.and_local_timezone(Local).unwrap())
}

fn a_las(hora: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hora, 0, 0)
}

fn main() -> Result<(), Box<dyn Error>> {
    let ruta = std::env::var_os("MOON_DB").ok_or("Define MOON_DB con una ruta.")?;
    let ruta = PathBuf::from(ruta);
    if ruta.exists() {
        return Err(format!("{} ya existe.", ruta.display()).into());
    }
    let ahora = std::env::var("MOON_AHORA").unwrap_or_else(|_| AHORA.into());
    let ahora = momento(NaiveDateTime::parse_from_str(&ahora, "%Y-%m-%dT%H:%M")?);
    // Lo de hoy se creó un poco antes.
    let mut d = Datos {
        almacen: Almacen::abrir(&ruta)?,
        hoy: ahora.dia,
        ahora: Momento {
            utc: ahora.utc - TimeDelta::minutes(30),
            ..ahora
        },
    };
    llenar(&mut d, &ahora)?;
    println!("Listo: {}", ruta.display());
    Ok(())
}

fn llenar(d: &mut Datos, ahora: &Momento) -> Resultado<()> {
    use Friccion::{Dificil, Facil, Normal};

    let t = d.sigue();
    let moon = d.almacen.crear_proyecto("Moon", &t)?.0;
    let lema = "Mi app personal: tareas, notas y menos distracciones.";
    d.almacen.editar_proyecto(moon, "Moon", lema, &t)?;
    let [papa, uni, casa] = ["App de papá", "Universidad", "Casa"].map(|nombre| {
        let t = d.sigue();
        d.almacen.crear_proyecto(nombre, &t)
    });
    let (papa, uni, casa) = (papa?.0, uni?.0, casa?.0);

    let t = d.sigue();
    let programacion = d.almacen.crear_carpeta("Programación", None, &t)?.0;
    let t = d.sigue();
    let js = d
        .almacen
        .crear_carpeta("JavaScript", Some(programacion), &t)?
        .0;
    let t = d.sigue();
    let back = d
        .almacen
        .crear_carpeta("Backend", Some(programacion), &t)?
        .0;

    let con = |proyecto: Option<Id>, friccion: Option<Friccion>, fecha: Fecha| Detalles {
        proyecto,
        friccion,
        fecha,
        ..Detalles::default()
    };
    let hoy = d.fecha(None, 0);

    let cache = d.tarea(
        "Dibujar el flujo de la caché",
        con(Some(uni), Some(Dificil), hoy),
        CACHE,
    )?;
    let ayer = d.fecha(None, -1);
    d.tarea("Enviar la solicitud", con(None, Some(Normal), ayer), "")?;
    let semana = d.fecha(Some(0), 4);
    let mvp = d.tarea("MVP de Moon", con(Some(moon), Some(Dificil), semana), MVP)?;
    let t = d.sigue();
    d.almacen.mostrar_en_notas(mvp, &t)?;
    d.friccion(d.sub(mvp, "Pantalla Tareas")?, Dificil)?;
    d.entrega(d.sub(mvp, "Pantalla Notas")?, 2)?;
    let bloqueo = d.sub(mvp, "Bloqueo")?;
    d.entrega(bloqueo, 6)?;
    d.friccion(bloqueo, Normal)?;

    d.tarea("Barrer", con(Some(casa), Some(Facil), hoy), "")?;
    let dentista = Detalles {
        hora: a_las(16),
        ..con(None, Some(Normal), hoy)
    };
    d.tarea("Llamar al dentista", dentista, "")?;
    let informe = d.tarea(
        "Corregir el informe",
        con(Some(uni), Some(Normal), hoy),
        "Arreglar la tabla 2 y las citas que faltan.",
    )?;
    d.tarea("Comprar pan", con(Some(casa), Some(Facil), hoy), "")?;
    for id in [cache, informe, mvp] {
        let t = d.sigue();
        d.almacen.tomar(id, &t)?;
    }
    let resumen = d.hecha("Resumen de redes", 0, uni)?;
    d.hecha("Pagar el internet", 0, casa)?;
    d.hecha("Lavar los platos", 0, casa)?;

    let fecha = d.fecha(Some(1), 3);
    let final_ = d.tarea(
        "Exposición final",
        con(Some(uni), Some(Dificil), fecha),
        "Diez minutos sobre cómo una app decide qué recordar. Abrir con un ejemplo.",
    )?;
    let pasos = [
        "Buscar 3 fuentes",
        "Escribir el guion",
        "Hacer las diapositivas",
        "Ensayar",
    ];
    d.subtareas(final_, &pasos)?;
    for (paso, friccion) in pasos.iter().zip([Facil, Normal, Dificil]) {
        d.friccion(d.sub(final_, paso)?, friccion)?;
    }
    for (titulo, dia, hora) in [
        ("Repasar LRU", 1, None),
        ("Corregir el ensayo", 2, None),
        ("Entregar el ensayo", 4, a_las(18)),
    ] {
        let fecha = d.fecha(None, dia);
        let detalles = Detalles {
            hora,
            ..con(Some(uni), None, fecha)
        };
        d.tarea(titulo, detalles, "")?;
    }
    let fecha = d.fecha(None, 5);
    let aseo = d.tarea("Aseo de la casa", con(Some(casa), Some(Normal), fecha), "")?;
    d.subtareas(aseo, &["Trapear", "Lavar los baños", "Lavar la ropa"])?;
    let wireframes = d.tarea("Wireframes", con(Some(papa), Some(Normal), Fecha::Sin), "")?;
    d.subtareas(
        wireframes,
        &["Barra de arriba", "Menú de abajo", "Copiar los íconos"],
    )?;
    let iconos = d.sub(wireframes, "Copiar los íconos")?;
    let t = d.sigue();
    d.almacen.poner_proyecto(iconos, Some(moon), &t)?;
    d.friccion(iconos, Facil)?;
    d.tarea("Pasar notas de Obsidian", Detalles::default(), "")?;
    d.tarea("Capítulo 3 del libro", Detalles::default(), "")?;
    let fecha = d.fecha(Some(7), 8);
    d.tarea("Repasar redes", con(Some(uni), Some(Dificil), fecha), "")?;
    let fecha = d.fecha(None, 7);
    d.tarea("Pagar el arriendo", con(Some(casa), None, fecha), "")?;
    let fecha = d.fecha(Some(8), 11);
    d.tarea(
        "Identidad de marca",
        con(Some(papa), Some(Normal), fecha),
        "",
    )?;
    let fecha = d.fecha(None, 9);
    let parcial = Detalles {
        hora: a_las(8),
        ..con(Some(uni), Some(Dificil), fecha)
    };
    let parcial = d.tarea("Parcial 3", parcial, "")?;
    d.subtareas(parcial, &["Repasar ejercicios", "Hacer un resumen"])?;
    let repasar = d.sub(parcial, "Repasar ejercicios")?;
    d.entrega(repasar, 7)?;
    d.friccion(repasar, Dificil)?;
    let t = d.sigue();
    d.almacen.guardar_texto(repasar, EJERCICIOS, &t)?;
    d.entrega(d.sub(parcial, "Hacer un resumen")?, 8)?;
    let fecha = d.fecha(None, 11);
    let cita = Detalles {
        hora: a_las(15),
        ..con(None, None, fecha)
    };
    d.tarea("Cita médica", cita, "")?;
    let fecha = d.fecha(None, 14);
    d.tarea("Matrícula", con(Some(uni), None, fecha), "")?;
    let fecha = d.fecha(None, 19);
    d.tarea("Cumpleaños de Ana", con(None, None, fecha), "")?;
    for (titulo, dia, proyecto) in [
        ("Elegir el nombre", -1, moon),
        ("Dibujar la pantalla Home", -2, moon),
        ("Mercado", -2, casa),
        ("Parcial de cálculo", -5, uni),
        ("Leer el capítulo 2", -6, uni),
        ("Hablar con papá de la app", -8, papa),
        ("Entregar el taller", -10, uni),
        ("Lavar la ropa", -12, casa),
        ("Primeros bocetos", -13, moon),
        ("Pagar la matrícula", -18, uni),
    ] {
        d.hecha(titulo, dia, proyecto)?;
    }

    d.nota("Event loop", 2, Some(js), None, EVENT_LOOP)?;
    d.nota("Promesas", 5, Some(js), None, PROMESAS)?;
    d.nota("Closures", 9, Some(js), None, CLOSURES)?;
    d.nota("Conceptos de JavaScript", 12, Some(js), None, CONCEPTOS)?;
    d.nota("Caché LRU", 1, Some(back), None, LRU)?;
    let indices = "Leer es más rápido, escribir cuesta un poco más.";
    d.nota("Índices en bases de datos", 7, Some(back), None, indices)?;
    d.nota("Ideas de regalos", 3, None, None, REGALOS)?;
    d.nota("Mudanza", 4, None, None, MUDANZA)?;
    let redes = "TCP confirma cada entrega; UDP no espera a nadie.";
    d.nota("Lo que aprendí de redes", 0, None, Some(uni), redes)?;
    let ideas = "Que se entienda sin explicaciones. Letra grande.";
    d.nota("Ideas para la app", 0, None, Some(papa), ideas)?;
    let porque = "Dejar de perder el día y tener todo en un solo lugar.";
    d.nota("Por qué hago Moon", 0, None, Some(moon), porque)?;

    // Instagram se acaba de aflojar: no se puede otra vez en dos semanas.
    d.almacen.cambiar_instagram(15, 19, ahora)?;
    d.almacen.cambiar_instagram(20, 19, ahora)?;

    let lectura = rutinas(d, ahora)?;

    // Los de los seis días anteriores no llevan nombre: solo se cuentan.
    for (i, cuantos) in [3, 5, 2, 0, 4, 6].into_iter().enumerate() {
        for n in 0..cuantos {
            d.pomodoro(i as i64 - 6, 540 + n * 30, &[])?;
        }
    }
    d.pomodoro(0, 425, &[lectura])?;
    d.pomodoro(0, 455, &[lectura])?;
    d.pomodoro(0, 530, &[resumen])?;
    d.pomodoro(0, 590, &[cache, informe])
}

/// Las del lateral, con seis semanas de historia. Devuelve la de Lectura.
fn rutinas(d: &mut Datos, ahora: &Momento) -> Resultado<Id> {
    let todos = DiasSemana::TODOS;
    let mut lectura = None;
    for (nombre, dias, hora, k, hecha) in [
        ("Inglés", DiasSemana::LUNES_A_VIERNES, None, 3, false),
        ("Medicamento", todos, a_las(14), 7, false),
        ("Lectura", todos, None, 9, true),
        ("Tender la cama", todos, None, 2, true),
    ] {
        let mut inicio = d.sigue();
        inicio.utc -= TimeDelta::days(41);
        inicio.dia = inicio.dia - Days::new(41);
        let (id, _) = d.almacen.crear_rutina(nombre, dias, hora, &inicio)?;
        // La misma cuenta del prototipo para decidir qué días se cumplió.
        for (i, dia) in inicio.dia.iter_days().take(41).enumerate() {
            let cumplida = 8 * ((i * k + (i * i) % 11) % 10) < 32 + i;
            if cumplida && dias.incluye(chrono::Datelike::weekday(&dia)) {
                d.almacen.marcar_rutina(id, dia, true, ahora)?;
            }
        }
        if hecha {
            d.almacen.marcar_rutina(id, ahora.dia, true, ahora)?;
        }
        if nombre == "Lectura" {
            lectura = Some(id);
        }
    }
    Ok(lectura.expect("Lectura está en la lista"))
}
