//! CLI help for the workspace tools. JSON keys and error codes are stable across languages.
pub fn parse<T: clap::Parser>() -> T {
    let args: Vec<_> = std::env::args_os().collect();
    let spanish = args
        .windows(2)
        .find(|a| a[0] == "--lang")
        .map(|a| a[1] == "es")
        .or_else(|| {
            args.iter()
                .find_map(|arg| arg.to_str()?.strip_prefix("--lang=").map(|v| v == "es"))
        })
        .unwrap_or_else(|| std::env::var("AXIOMA_LANG").is_ok_and(|s| s == "es"));
    match T::try_parse_from(args) {
        Ok(v) => v,
        Err(e) if e.kind() == clap::error::ErrorKind::DisplayHelp => {
            let mut help = e.to_string();
            for &(en, es) in WORDS {
                help = help.replace(en, if spanish { es } else { en });
            }
            print!("{help}");
            std::process::exit(0)
        }
        Err(e) => e.exit(),
    }
}
const WORDS: &[(&str, &str)] = &[
    ("Usage:", "Uso:"),
    ("Options:", "Opciones:"),
    ("Arguments:", "Argumentos:"),
    ("Print help", "Mostrar ayuda"),
    ("Print version", "Mostrar versión"),
    ("possible values:", "valores posibles:"),
    ("default:", "por defecto:"),
    ("[OPTIONS]", "[OPCIONES]"),
    ("Help language", "Idioma de ayuda"),
    (
        "Offline domain routing and shard planning",
        "Enrutamiento local y planificación de componentes",
    ),
    (
        "Inspect, import or query memory",
        "Inspeccionar, importar o consultar memoria",
    ),
    (
        "Reproduce the bilingual measurements",
        "Reproducir las mediciones bilingües",
    ),
    (
        "Local llama.cpp server. Omit to run only offline controls.",
        "Servidor local llama.cpp. Omite esta opción para las pruebas sin conexión.",
    ),
    (
        "Add a JSON node to a new file",
        "Añadir un nodo JSON a un archivo nuevo",
    ),
    ("Select a domain explicitly", "Elegir un dominio explícito"),
    (
        "Read shard definitions from JSON",
        "Leer las definiciones de componentes en JSON",
    ),
    (
        "Maximum declared memory in MiB",
        "Memoria declarada máxima en MiB",
    ),
    ("Select a hierarchy path", "Elegir una ruta de la jerarquía"),
    ("Publish to a new file only", "Guardar en un archivo nuevo"),
    (
        "Isolate malformed legacy paths",
        "Aislar rutas antiguas mal formadas",
    ),
    (
        "Read paragraphs as unverified sessions",
        "Leer párrafos como sesiones sin verificar",
    ),
    (
        "Read scoped tool requests from standard input",
        "Leer solicitudes de herramientas por la entrada estándar dentro del ámbito seleccionado",
    ),
    (
        "Return provenance without the stored text",
        "Devolver el origen sin el texto guardado",
    ),
    (
        "Run an offline cube move",
        "Ejecutar un movimiento del cubo sin conexión",
    ),
    (
        "Run the optional grammar classifier",
        "Ejecutar el clasificador opcional con gramática",
    ),
    (
        "Use the second evaluation set",
        "Usar el segundo conjunto de evaluación",
    ),
];
