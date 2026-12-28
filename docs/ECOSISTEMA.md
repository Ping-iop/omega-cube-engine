# Axioma-Omega, Omega-Cube y MARP en Rust

[English](ECOSYSTEM.md) · [Español](ECOSISTEMA.md) · [Resultados](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTADOS.md) · [Auditoría](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/AUDITORIA.md)

## Qué hace cada componente

En **0.4.0**, MARP elige un tema, Omega-Cube recupera registros admisibles y Axioma comprueba la pregunta y la respuesta. La inspección local, el enrutamiento, la puntuación y la importación funcionan en Rust. Solo la generación y el clasificador opcional con modelo necesitan un servicio de inferencia independiente. Los dos proyectos públicos comparten las mismas [fuentes del motor](../engine). [Axioma](https://github.com/Ping-iop/Axion_Protocol) incluye además Studio, la API HTTP y la lectura de archivos de modelos.

Las instalaciones anteriores de Python siguen disponibles. El programa no reemplaza automáticamente procesos, bases de datos ni ajustes de inicio. Hay puntos de retorno para el [motor anterior](https://github.com/Ping-iop/omega-cube-engine/tree/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc) y [Axioma anterior](https://github.com/Ping-iop/Axion_Protocol/tree/357197fc056ac5a8eacd09daee26e54be1459f60).

## En cualquiera de los dos proyectos

```powershell
cargo build --locked --release --workspace --all-features
cargo test --locked --release --workspace --all-features
.\target\release\marp.exe --lang es "Gravedad superficial de Marte"
.\target\release\marp.exe "Gravedad superficial de Marte" --shards engine/fixtures/shards.json --budget-mib 768
.\target\release\omega-cube.exe engine/fixtures/lab.json --query energía --scope PHYSICS.LAB
.\target\release\omega-cube.exe engine/fixtures/lab.json --scope PHYSICS.LAB --query energía --assemble --threshold 0.1 --provenance
```

La etiqueta esperada es `science`, la política es `ASTROPHYSICS` y el componente previsto es `science-local`. La consulta al grafo devuelve solo `energy`. El registro `excluded` es un control negativo intencional. El inglés es el idioma inicial. Usa `--lang es` o `AXIOMA_LANG=es` para la ayuda en español. Los campos, códigos, identificadores y la pregunta conservan su escritura.

## En el proyecto Axioma

```powershell
.\target\release\axioma.exe --lang es route "Gravedad superficial de Marte" --cube engine/fixtures/lab.json --branch LAB --json
.\target\release\axioma.exe --lang es query "Gravedad superficial de Marte" --domain AUTO --cube engine/fixtures/lab.json --branch LAB --url http://127.0.0.1:8082 --json
.\target\release\axioma.exe --lang es serve --cube engine/fixtures/lab.json --branch LAB --port 8124
```

El primer comando muestra `gravity` sin abrir una conexión. El segundo necesita un servidor local llama.cpp. Para fijar una política usa `--domain CHEMISTRY`. En `query` se conserva PHYSICS por defecto. `--marp-url` activa el clasificador opcional en dos etapas. `--router` usa el clasificador anterior de Axioma. Ambos requieren direcciones locales y son incompatibles con `--domain`. En Studio elige **Consultar modelo**, **AUTO · MARP**, **Abrir Omega-Cube**, escribe la rama y pulsa **Vista previa sin conexión**. La opción de memoria del dominio corresponde al almacén independiente de Axioma.

### Orden y resultados

1. Verifica la longitud de la entrada, entre 1 y 65.536 bytes UTF-8, y las políticas activas. El modo automático revisa todos los dominios antes de clasificar. El modo directo revisa el dominio elegido. Si hay veto o negación reconocida se detienen las llamadas.
2. MARP local lee solo la pregunta. Cuando falta información o hay empate devuelve `FLAGGED / route_review` sin texto generado. La vía con modelo busca primero palabras en orden y después usa la [plantilla](../engine/marp/src/prompt.txt), 300 caracteres de la pregunta, una gramática de 12 etiquetas, temperatura cero y hasta 12 tokens. Un error provoca `router_failure`. Una magnitud que coincide con un solo dominio puede precisar una ruta inferida.
3. Recupera registros de la rama elegida por el operador. El contexto del grafo solo se permite con generación local. Las líneas JSON son datos sin verificar. Se seleccionan hasta tres de las primeras ocho coincidencias, de hasta 2.048 bytes serializados cada una, con un máximo conjunto de 4.096 bytes incluidos los saltos de línea. Se omiten las que exceden el límite. Las instrucciones y el otro almacén tienen límites independientes. No se abren enlaces del grafo. El texto almacenado puede influir en el modelo.
4. Genera únicamente si se solicita y evalúa la salida. `PREVIEW` y `APPROVED` devuelven código 0, `FLAGGED` devuelve 1, una entrada de consola inválida 2, `VETOED` 3 y un fallo del proveedor 4. `provider_calls` cuenta invocaciones de generación, `generation_http_attempts` envíos al proveedor, `classifier_calls` envíos al clasificador y `embedding_calls` permanece en cero en esta vía. `cube_ids` distingue los registros del grafo de `memory_ids` y de la evidencia de reglas. El linaje válido no garantiza que el contenido sea cierto.

## Importación y operaciones

```powershell
.\target\release\omega-cube.exe anterior.json --out revisado.json
.\target\release\omega-cube.exe anterior.json --quarantine --out aislado.json
.\target\release\omega-cube.exe revisado.json --scope PHYSICS.LAB --ingest notas.txt --out con-notas.json
.\target\release\omega-cube.exe revisado.json --scope PHYSICS.LAB --suggest ene
```

El segundo comando se reserva para rutas antiguas mal formadas anteriores a v4. Comprueba la cantidad en cuarentena. El origen se abre solo para lectura. Se valida el resultado, se sincroniza un archivo temporal contiguo y se publica sin sobrescribir el destino. La apertura reconstruye los índices. Conserva el original y verifica los identificadores antes de cambiar de archivo. La memoria se guarda en texto plano.

- **Esquema.** Objeto con `nodes` indexado por `node_id` único, `axiom_ids` y `edges` opcional. Se acepta la versión ausente, 0, 2, 3 o 4. Se rechazan las claves duplicadas, versiones desconocidas, enlaces rotos, tipos inválidos y raíces inconsistentes. Consulta el [ejemplo](../engine/fixtures/lab.json) y el [validador](../engine/omega/src/lib.rs). Se aplican simultáneamente 16 MiB, 50.000 nodos, 200.000 aristas tipadas, 32 rutas por nodo, 32 coordenadas y 65.536 bytes por contenido. Las coordenadas y la confianza se miden entre 0 y 1. Las seis dimensiones de gris son porcentajes. Los campos adicionales se conservan.
- **Ámbito.** Segmentos en mayúsculas separados por puntos. Se admite la barra antigua y se rechazan los segmentos vacíos. `D.LAB` incluye `D.LAB.A` y excluye `D.LAB2`. Todas las rutas del nodo y su linaje deben pertenecer al ámbito. La cuarentena conserva las rutas inválidas fuera de los resultados admisibles. Los párrafos importados como `SESSION` tienen confianza cero. Nunca se promueve automáticamente una respuesta a axioma.
- **Aristas.** Las aristas `HIERARCHICAL` forman un grafo dirigido acíclico. Se permiten asociaciones recíprocas. Se verifican los extremos de `ASSOCIATION`, `CAUSAL`, `SUMMARY_OF` y `TEMPORAL`. `--add` recibe un nodo JSON. Dos opciones `--associate` crean un par recíproco. Ambas operaciones requieren `--out`.
- **Herramientas.** Ejecuta `omega-cube.exe engine/fixtures/lab.json --stdio --scope PHYSICS.LAB` para usar MCP JSON-RPC con un mensaje por línea. Hay seis herramientas de lectura para consultas, varios temas, ensamblado, estadísticas, linaje y difusión. Un destino nuevo `--out` habilita además aprendizaje provisional y asociación. Cierra la entrada estándar normalmente para publicar. Una interrupción puede impedir la escritura. El cliente no elige archivos ni ramas. Los argumentos son más restringidos que en el servicio Python. Comprueba la compatibilidad del cliente antes de cambiarlo.

## Matemáticas y límites numéricos

**MARP.** Se normalizan las mayúsculas y se eliminan marcas diacríticas combinantes. Para $h_d$ palabras clave distintas del dominio $d$, $k_d=h_d/\max(1,\max_j h_j)$. El [enrutador](../engine/marp/src/lib.rs) reconoce también una señal aritmética, una frase de bases de datos y una ambigüedad en instrucciones de escritura. La vía local usa $k_d$. La biblioteca admite apoyo validado por ámbito $g_d\in[0,1]$. Los alias se agrupan por máximo. Con apoyo positivo la puntuación es $0.4k_d+0.6g_d$. Si no hay evidencia positiva o la diferencia entre los dos primeros es inferior a $10^{-9}$ se solicita revisión. Los pesos ordenan candidatos. `math` corresponde a `MATHEMATICS`, `code` a `COMPUTER_SCIENCE`, `engineering` a `ENGINEERING_CAMERA`, `medical` a `BIOLOGY_HUMAN` y `science` a `PHYSICS` con señales de astronomía, agua o química para `ASTROPHYSICS` y `CHEMISTRY`. Los demás temas usan `GENERAL`. Una etiqueta no garantiza reglas activas.

La incertidumbre opcional usa $p_i=\exp((z_i-\max z)/T)/\sum_j\exp((z_j-\max z)/T)$ con $T>0$, y $H=-\sum_{p_i>0}p_i\ln(p_i)/\ln n$ si $n>1$, cero para una clase. Restar el máximo conserva las proporciones y evita desbordar la exponencial. Este diagnóstico es independiente del enrutamiento.

**Admisión.** Para los componentes habilitados y únicos $S$ se exigen costos conocidos positivos $c_i$ en MiB, suma comprobada de enteros y $\sum_{i\in S}c_i\le B$. Un presupuesto cero impide cualquier asignación positiva. Se exigen las capacidades solicitadas y se priorizan mayor prioridad y menor costo. La precarga planificada usa el tema siguiente más frecuente si cabe. Un rechazo conserva el plan anterior. Los modos wrapper, nativo e híbrido son metadatos. La residencia en GPU y el arranque de modelos son externos.

**Linaje.** Para profundidad $d=|L|-1$, $s=\min(s_{\rm guardada},0.7^d)$. Si falta la saturación se toma uno. Una raíz registrada puede omitir la cadena. Las demás requieren identificadores únicos, prefijos válidos desde la raíz y el propio nodo al final. Si hay varias raíces, sin un tono de origen único y con saturación explícita, se aplica de forma conservadora el número de padres como profundidad. Todos los ancestros deben cumplir los criterios. Se exigen $d\le4$, $s\ge0.24$ y confianza mínima de 0,3. A profundidad cuatro $s\le0.2401$ y a cinco $s\le0.16807$. El valor 0,85 del mapeo antiguo difiere de la [constante del motor Python](https://github.com/Ping-iop/omega-cube-engine/blob/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc/omega_cube/color_chain.py). El control de ensamblado acepta todos los identificadores admisibles, marca un conjunto parcial y veta un conjunto vacío o sin elementos admisibles. El tono circular es $\arg\sum_j w_j e^{i\theta_j}$, indefinido para magnitudes de hasta $10^{-12}$.

**Evidencia.** En orden de factualidad, relevancia, actualidad, coherencia, procedencia y especificidad, $G=(35f+25r+10t+15c+10p+5s)/10000$ con valores de 0 a 100. Una dimensión ausente recibe 50. Si falta el perfil se usa la confianza $C$. Los pesos suman 100, por lo que $G\in[0,1]$. La calidad es $Q=C G s_{\rm linaje}$. Son características configuradas.

**Recuperación.** El vector de 256 posiciones suma palabras, pares adyacentes y términos de la jerarquía principal una vez. El último byte de MD5 elige posición y el último bit de SHA-1 el signo. Es una convención de indexación. Se normalizan en norma L2 los vectores no nulos. Sean $v$ el producto escalar y $u$ la fracción de términos normalizados distintos de la consulta presentes en el texto. Con $b=0.70u+0.30\max(0,v)$, el modo holográfico ordena por $v$, el jerárquico por $b/(1+0.1d_{\rm relativa})$, el de señales múltiples por $bQ$ y el combinado parte de $r=b(0.75+0.25Q)$. Tres iteraciones usan $m_{t+1}=0.8r+0.2P^\top m_t$, $m_0=r$, con distribución uniforme entre vecinos admisibles y retención propia si no hay salidas. Difusión devuelve $m_3$. El método combinado usa $0.8r+0.2m_3$ y exige coincidencia positiva. Los empates se resuelven por identificador ascendente. El recorrido lineal depende de las dimensiones por nodo, las rutas y las aristas. Los marcadores exactos son una tarea léxica sencilla y puede haber colisiones. Cube Move usa un umbral de coseno y permite expandir un salto dentro del presupuesto.

**Investigación opcional.** Para espectro $K$ de módulo uno y simetría conjugada, la vinculación es $y=F^{-1}(K\odot Fx)$. Multiplicar por $\overline K$ recupera $x$ porque $K\overline K=1$. Las frecuencias 0 y 128 quedan fijas. La inversa divide por 256. Se prueba con vectores f64 finitos, ceros, claves vacías y error absoluto máximo inferior a $10^{-12}$ en los ejemplos normalizados. Al superponer señales puede haber interferencia.

Una observación gaussiana independiente $(x,w)$ actualiza media y varianza $(\mu,v)$ a $\mu'=\mu+v(x-\mu)/(v+w)$ y $v'=vw/(v+w)$. Las distribuciones inmutables o de varianza cero se conservan. Se exige varianza de evidencia positiva. Las sesiones correlacionadas incumplen la independencia. El recocido opcional acepta un incremento $\Delta$ con probabilidad $\exp(-\Delta/T)$ y multiplica $T$ por 0,985 hasta un mínimo de $10^{-8}$. No garantiza el óptimo. La detección de negación solo reconoce términos iguales en el mismo orden con paridad de negación opuesta.

Consulta [reglas, aritmética y matrices de Axioma](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/MATEMATICAS.md) y [cobertura de la implementación](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/AUDITORIA.md).
