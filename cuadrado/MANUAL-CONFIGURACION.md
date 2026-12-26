# Cuadrado: manual de configuración

Cómo cambiar el tamaño, el aspecto, la dificultad y los laberintos. Para saber cómo se
juega, consulta el [manual del juego](MANUAL-JUEGO.md).

## Dónde se configura

Hay tres sitios. Si un parámetro está en varios, gana el que va más abajo:

1. **`cuadrado.conf`**: tus valores habituales.
2. **La plantilla** (el fichero del laberinto): puede llevar sus propios parámetros.
3. **La línea de comandos**: solo para esa partida.

Lo que no esté en ninguno toma el valor por defecto del programa.

> **Si cambias algo en `cuadrado.conf` y no se nota**, mira si la plantilla lo fija. Las
> que guarda el editor llevan dentro el tamaño, la velocidad, la altura de los muros, la
> inclinación y los colores.

### En `cuadrado.conf`

Un `nombre = valor` por línea. Las que empiezan por `#` son comentarios. No pongas
comentarios detrás de un valor.

```conf
enemigos = 10
vision = 4
```

El fichero se busca en la carpeta desde la que ejecutas el juego, igual que las
plantillas y las imágenes.

### En la línea de comandos

Los mismos nombres con `--` delante. Con `cargo run`, van detrás de un `--` suelto:

```sh
cargo run -- --enemigos 10 --vision 4
```

También vale `--enemigos=10`. Si un nombre o un valor no es válido, el programa avisa y
muestra la lista de opciones.

## Parámetros

«Por defecto» es lo que usa el programa si no se indica en ningún sitio. Tu
`cuadrado.conf` puede tener otro valor.

### Panel y ventana

| Parámetro | Valores | Por defecto | Qué hace |
|---|---|---|---|
| `horizontales` | 1 a 50 | 3 | Huecos a lo ancho |
| `verticales` | 1 a 50 | 3 | Huecos a lo alto |
| `tamano-hueco` | 0.5 a 20 | 3 | Lado de cada hueco, en cm |
| `divisiones` | 1 a 10 | 5 | Cuadros en los que se parte cada hueco, por lado |
| `px-por-cm` | 5 a 300 | 36.2 | Píxeles por cm de tu pantalla |
| `vista` | `3d`, `2d` | `3d` | Cómo se ve |

- Los decimales van con punto: `0.5`.
- Un **hueco** es lo que ocupa un muro. Los **cuadros** son las partes en las que lo divide
  `divisiones`: los personajes avanzan de cuadro en cuadro, pero su tamaño, su velocidad y
  el alcance de los golpes no cambian. Con `divisiones = 1` se anda de hueco en hueco.
- `divisiones` no cambia los laberintos: las plantillas siempre van por huecos.
- La ventana mide lo que sumen los huecos, con un máximo de 8192 píxeles por lado. En
  3D nunca es menor de 480.
- Para que los centímetros sean reales, divide el ancho de tu pantalla en píxeles entre
  su ancho en cm. Por ejemplo, 1920 / 53 = 36.2.

### Laberinto

| Parámetro | Valores | Por defecto | Qué hace |
|---|---|---|---|
| `plantilla` | uno o varios ficheros, o `ninguna` | `ninguna` | Laberintos que se juegan, en orden |
| `bloqueados` | 0 a 2499 | 0 | Muros al azar, si no hay plantilla |

- Con **varias plantillas** separadas por comas, al completar un mapa se carga el siguiente,
  hasta terminar la lista: `plantilla = abierto1.txt, laberinto.txt`. Se puede repetir
  alguna, y los nombres no pueden llevar comas.
- Cada mapa puede fijar sus propios parámetros (tamaño, enemigos, cofres, colores...), y no
  pasan al siguiente. La excepción es `vista`: vale la del primero para todos.
- Todos los ficheros se comprueban al abrir el juego. Si alguno falta o está mal, no empieza.
- Los muros al azar nunca dejan zonas sin acceso, y cambian cada vez que abres el juego.
- Con plantilla, `bloqueados` no se usa. Pero si lo pides en la línea de comandos, se
  ignora la plantilla de `cuadrado.conf`.
- Como mucho puede haber un muro menos que huecos, porque el central queda libre.

### Partida

| Parámetro | Valores | Por defecto | Qué hace |
|---|---|---|---|
| `cofres` | 0 a 100 | 5 | Cofres del tesoro que hay que abrir para ganar |
| `vida-cofre` | 0 a 100 | 20 | Vida que devuelve cada cofre al abrirlo |
| `objetos` | 0 a 100 | 10 | Comida y cálices repartidos al azar; sin enemigos no aparecen |
| `vida-objeto` | 0 a 100 | 5 | Vida que devuelve cada comida o cáliz |
| `enemigos` | 0 a 100 | 5 | Enemigos repartidos al azar |
| `hechiceros` | 0 a 100 | 0 | Enemigos que lanzan bolas de lejos, además de los anteriores |
| `atacantes` | 0 a 100 | 2 | Enemigos que atacan a la vez; con 0 te persiguen sin golpear. No cuenta para los hechiceros |
| `coste-onda` | 0 a 100 | 50 | Energía que gasta cada onda; con 0 es gratis y no hay barra |
| `recarga-energia` | 0 a 100 | 10 | Energía que se recupera por segundo; con 0, nunca |
| `vision` | 0 a 50 | 6 | Huecos que ves a tu alrededor; con 0 se ve todo |
| `antorchas` | 0 a 50 | 8 | Una cada tantos huecos de pasillo; con 0 no hay |
| `minimapa` | `si`, `no` | `si` | Mapa de lo descubierto, arriba a la derecha (3D) |
| `velocidad` | 1 a 60 | 12 | Huecos por segundo con la flecha pulsada |
| `saltar-muros` | `si`, `no` | `no` | Si el salto pasa por encima de un muro |

- Con `cofres = 0` se gana al acabar con los enemigos. Si tampoco hay enemigos, la partida
  no termina.
- En `antorchas`, un número **menor** pone **más**. Las dos paredes de un pasillo
  estrecho comparten la cuenta, y la primera va a mitad de esa distancia: los pasillos
  muy cortos se quedan sin ninguna.

### Aspecto

| Parámetro | Valores | Por defecto | Qué hace |
|---|---|---|---|
| `personaje` | `guerrera`, `ascua`, `cubo`, un `.png` | `guerrera` | Quién se mueve |
| `textura-muros` | `piedra`, `tierra`, `ninguna`, un `.png` o `.jpg` | `piedra` | Con qué se cubren los muros |
| `textura-suelo` | los mismos | `tierra` | Con qué se cubre el suelo |
| `altura-muros` | 0.1 a 3 | 2 | Altura de los muros, en huecos (3D) |
| `inclinacion` | 20 a 90 | 55 | Cámara al empezar, en grados; 90 es desde arriba (3D) |

### Colores

| Parámetro | Por defecto | Qué colorea |
|---|---|---|
| `color` | `naranja` | El cubo y la túnica de `ascua` |
| `color-bloqueados` | `B71C1C` | Los muros, con `textura-muros = ninguna` |
| `color-fondo` | `1E1E2E` | El suelo, con `textura-suelo = ninguna` |
| `color-lineas` | `585B70` | Las líneas de la rejilla; sobre un suelo con textura se ven más tenues |

Admiten un nombre (`rojo`, `verde`, `azul`, `amarillo`, `naranja`, `morado`, `rosa`,
`blanco`, `gris`, `negro`) o un código `RRGGBB`. En la línea de comandos, escribe el
código sin `#` o entre comillas.

En 3D, el color que rodea el panel es una versión oscura de `color-fondo`, aunque el
suelo tenga textura.

## Ejemplos

```sh
# Más difícil: muchos enemigos y poca vista
cargo run -- --enemigos 20 --vision 3

# Difícil de otra manera: a cubierto de los hechiceros
cargo run -- --enemigos 5 --hechiceros 10

# Pasear sin enemigos ni cofres, con todo el mapa a la vista
cargo run -- --enemigos 0 --hechiceros 0 --cofres 0 --vision 0

# Muros al azar en un panel pequeño, con huecos de 1.5 cm
cargo run -- --horizontales 15 --verticales 15 --tamano-hueco 1.5 --bloqueados 60

# Otro laberinto, visto en 2D
cargo run -- --plantilla prototipo1.txt --vista 2d

# Cámara más alta, para que los muros no tapen los pasillos
cargo run -- --inclinacion 70

# Colores lisos, sin texturas
cargo run -- --textura-muros ninguna --textura-suelo ninguna --color-bloqueados azul
```

## Laberintos

### Con el editor

Desde la carpeta `laberinto`, que está junto a `cuadrado`:

```sh
cargo run
```

| Acción | Cómo |
|---|---|
| Poner muros | Botón izquierdo; puedes arrastrar |
| Quitar muros | Botón derecho; puedes arrastrar |
| Girar la cámara (3D) | Arrastrar con el botón central |
| Desplazarla (3D) | Mayús + arrastrar con el botón central |
| Acercar o alejar (3D) | Rueda |
| Volver a ver todo (3D) | Botón «Encuadrar» |
| Cambiar de vista | Botón «Ver en 2D» o «Ver en 3D» |

1. En **Configuración**, elige el tamaño, la velocidad, los muros, la cámara y los
   colores. Se guardan con el laberinto.
2. Dibuja los muros. El hueco central queda siempre libre, porque ahí empieza el
   personaje.
3. Escribe un nombre y pulsa **Guardar**. El fichero `.txt` se guarda en la carpeta del
   juego. El editor avisa si quedan zonas a las que no se puede llegar.
4. Para jugar en él, desde la carpeta `cuadrado`:

```sh
cargo run -- --plantilla "nombre.txt"
```

Para que sea el habitual, ponlo en `cuadrado.conf`: `plantilla = nombre.txt`.

#### Editar un laberinto ya creado

1. Pulsa **Abrir**, arriba, y elige el fichero. También puedes abrirlo al arrancar, desde la
   carpeta `laberinto`: `cargo run -- abierto1.txt`.
2. Cambia los muros o la configuración.
3. Pulsa **Guardar**. Con el mismo nombre se actualiza ese fichero; si escribes otro, se crea
   una copia y el original no cambia.

Si añadiste a mano otros parámetros (`enemigos`, `cofres`...) o comentarios, se conservan al
guardar. Los comentarios pasan a estar antes de los muros.

El editor no enseña cofres, comida, enemigos, antorchas ni oscuridad: eso solo está en el juego.

### A mano

Una plantilla es un fichero de texto:

```text
# Parámetros, si quieres fijar alguno
horizontales = 9
verticales = 7
enemigos = 2

# Muros: columna,fila
1-9,1
1-9,7
1,2-6
9,2-6
3,3 7,5
```

- Las coordenadas son `columna,fila` y cuentan desde `1,1`, arriba a la izquierda.
- `3-8,2` son las columnas 3 a 8 de la fila 2; `1,2-6`, las filas 2 a 6 de la columna 1.
- Puede haber varias coordenadas por línea, separadas por espacios.
- El hueco central tiene que quedar libre. En un panel de 9 x 7 es `5,4`, y en uno de
  50 x 50, `26,26`.
- Dentro de una plantilla no se pueden usar `plantilla` ni `bloqueados`.

## Imágenes propias

**Texturas.** Un `.png` o `.jpg` que se pueda repetir sin que se noten los bordes. La
imagen ocupa 4 x 4 huecos; si no es cuadrada, se deforma. Si mide más de 2048 píxeles,
se reduce al cargarla.

```conf
textura-suelo = mi-suelo.jpg
```

**Personajes.** Un `.png` cuadrado con 10 x 10 dibujos del mismo tamaño y fondo
transparente o liso. Las filas se usan así:

| Fila | Contenido | Orden de los dibujos |
|---|---|---|
| 1 | Quieto | 4 de frente, 2 de espaldas, 2 a la izquierda, 2 a la derecha |
| 2 | Andar | 3 de frente, 3 de espaldas, 2 a la izquierda, 2 a la derecha |
| 3 | Correr | Igual que andar |
| 4 | Saltar | 5 a la derecha, 5 a la izquierda |
| 5 | Puñetazo | Igual que saltar |
| 6 | Patada | Igual que saltar |
| 7 | Carga del poder | Igual que saltar |
| 8 | Descarga | 2 del personaje y 3 de la onda a la derecha; lo mismo a la izquierda |
| 9 | Caída | Igual que saltar |
| 10 | No se usa | |

## Si algo falla

| Qué ocurre | Causa y solución |
|---|---|
| Un cambio en `cuadrado.conf` no se nota | La plantilla o la línea de comandos fijan otro valor |
| Sale un panel de 3 x 3 | No encuentra `cuadrado.conf`: ejecuta el juego desde la carpeta `cuadrado` |
| `falta un fichero en la lista de plantillas` | Sobra una coma en `plantilla` |
| `no tiene cofres ni enemigos` | Ese mapa no se puede completar, y no se llega al siguiente |
| `no se puede leer la plantilla` | El nombre está mal o el fichero no está en esa carpeta |
| `queda fuera del panel` | La plantilla tiene muros que no caben en el tamaño elegido |
| `panel demasiado grande` | Baja `tamano-hueco` o el número de huecos |
| `solo caben … enemigos`, `cofres` u `objetos` | No hay tantos huecos libres; se ponen los que caben |
| `huecos libres sin acceso` | El laberinto tiene zonas cerradas; se puede jugar igual |
| Las teclas no responden | La ventana no tiene el foco: haz clic en ella |
