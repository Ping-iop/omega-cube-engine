# Omega-Cube y MARP · Rust 0.4.0

[English](README.md) · **Español** · [Guía y matemáticas](docs/ECOSISTEMA.md) · [Mediciones](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTADOS.md) · [Auditoría y cobertura](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/AUDITORIA.md)

**Omega-Cube** recupera evidencia dentro de una rama elegida y verifica su linaje. **MARP** clasifica preguntas en inglés o español y comprueba si los componentes seleccionados caben en un presupuesto declarado de memoria. Ambos funcionan localmente en Rust. [Axioma-Omega](https://github.com/Ping-iop/Axion_Protocol/blob/master/README.es.md) los combina con reglas de entrada, inferencia, comprobación de respuestas, API local e interfaz de escritorio.

## Primer uso

```powershell
git clone https://github.com/Ping-iop/omega-cube-engine.git
cd omega-cube-engine
cargo build --locked --release --workspace
cargo test --locked --release --workspace
.\target\release\marp.exe --lang es "Gravedad superficial de Marte"
.\target\release\omega-cube.exe --lang es engine/fixtures/lab.json --query energía --scope PHYSICS.LAB
```

Busca `science` con la política `ASTROPHYSICS` y un único resultado `energy`. La ayuda está en inglés por defecto. Usa `--lang es --help` para español. Los nombres de campos son estables. Los ejemplos funcionan sin modelo ni Python.

## Componentes

- [MARP](engine/marp) ofrece enrutamiento local, integración con clasificador opcional, decisiones y planificación de costos. Ante empate o ausencia de coincidencia pide revisión. Los costos declarados se distinguen de la memoria gráfica medida.
- [Omega-Cube](engine/omega) permite importar, validar, buscar por ámbito, ejecutar Cube Move, consultar procedencia, probar funciones de investigación y usar MCP por entrada estándar. Los datos se guardan en texto plano. Conserva un respaldo y mantén la memoria personal fuera del repositorio.
- Los [ejemplos](engine/fixtures) incluyen un registro que se debe excluir y dos conjuntos bilingües. Una búsqueda literal mide una tarea muy concreta. La [prueba con otras preguntas](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTADOS.md) registró 29 decisiones correctas de 52, incluidas ocho abstenciones acertadas.

## Compatibilidad con Python

La [guía anterior](https://github.com/Ping-iop/omega-cube-engine/blob/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc/README.md) describe Python. Se conservan los archivos de `omega_cube/` para las instalaciones que dependen de sus importaciones, vectores externos, HNSW, servicios y experimentos históricos. Las interfaces de Rust cambian cómo se admiten, almacenan y recuperan los datos. Lee la [guía de migración](docs/ECOSISTEMA.md) antes de cambiar de versión. Los servicios en ejecución permanecen intactos.
