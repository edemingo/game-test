# Cuadrado: manual del juego

Recorres un laberinto a oscuras en busca de los cofres del tesoro. Lo vas descubriendo a
tu paso, enciendes las antorchas de las paredes y te enfrentas a los enemigos que hay
repartidos por él.

**Ganas** al abrir todos los cofres, aunque queden enemigos. Si hay varios mapas, pasas al
siguiente. **Pierdes** si te quedas sin
vida.

Para cambiar el laberinto, los colores, los enemigos o la cámara, consulta el
[manual de configuración](MANUAL-CONFIGURACION.md).

## Empezar

Desde la carpeta `cuadrado`:

```sh
cargo run
```

La primera vez tarda más, porque se compila. Empiezas siempre en el centro del
laberinto.

## Huecos y cuadros

El laberinto está hecho de **huecos**: lo que ocupa un muro, y lo que mide de ancho un
pasillo. Cada hueco del suelo se divide en 5 x 5 **cuadros** pequeños, y tanto tú como
los enemigos os movéis de cuadro en cuadro.

Solo cuenta el cuadro que pisas. El cuerpo es más grande que él y sobresale, así que
puedes arrimarte a un muro. Las distancias de este manual van en huecos.

## Controles

| Tecla | Qué hace |
|---|---|
| Flechas | Avanzar un cuadro. Si la mantienes pulsada, no paras de avanzar |
| Dos flechas a la vez | Avanzar en diagonal |
| Espacio | Saltar dos huecos hacia donde miras |
| Z | Golpear: primero un puñetazo y, si repites enseguida, una patada |
| X | Lanzar la onda de poder |
| Esc | Salir |
| 1 / 2 | Al acabar la partida: continuar / cerrar el programa |

Pulsar una flecha hacia un muro no te mueve, pero te gira hacia él. Así eliges hacia
dónde golpeas o saltas. También puedes golpear, saltar y lanzar la onda en diagonal.

### Cámara (solo en 3D)

| Ratón | Qué hace |
|---|---|
| Arrastrar | Girar la cámara e inclinarla |
| Rueda | Acercar o alejar |

Las flechas siguen a la cámara: «arriba» siempre es alejarse de ti en la pantalla,
aunque la hayas girado.

El muro que te tapa se vuelve algo transparente para que no te pierdas de vista. Los
que están más lejos no, y pueden esconder a un enemigo: gira la cámara o mírala más
desde arriba.

## Movimiento y salto

- Los muros y los enemigos vivos cortan el paso.
- En diagonal vas igual de rápido que en recto. No puedes colarte por la esquina de un
  muro; si vas en diagonal contra una pared, resbalas a lo largo de ella.
- Tú y los enemigos no podéis pisaros: entre dos cuerpos queda algo más de medio hueco.
- El salto avanza dos huecos. Si no cabes ahí, avanza lo que pueda.
- Los muros también paran el salto (se puede cambiar con `saltar-muros`).
- Puedes saltar **por encima de un enemigo** si hay sitio detrás.
- En 3D, mientras estás en el aire los golpes no te alcanzan.

## Ataques

| Ataque | Tecla | Alcance | Daño | Duración |
|---|---|---|---|---|
| Puñetazo o patada | Z | Un enemigo que tengas justo delante, a hueco y medio como mucho | 10 | 0,4 s |
| Onda de poder | X | Unos 6 huecos en línea recta, también en diagonal | Mata de un golpe | 1,3 s |

- La onda alcanza a **todos** los enemigos que encuentre en su camino y se para en el
  primer muro.
- La onda gasta **50 de energía**, y la barra llena son 100: tienes para dos seguidas. Se
  recuperan 10 por segundo, así que después hay una cada 5 segundos. La barra está azul
  si te llega para una onda, y gris si no. En ese caso X no hace nada; si la mantienes
  pulsada, la onda sale en cuanto hay energía. Los golpes no gastan.
- La onda tarda 0,7 s en cargarse. Hasta que termina no puedes
  moverte, y a un enemigo pegado a ti le da tiempo a golpearte.
- No hace falta apuntar con exactitud: vale con que el enemigo se aparte menos de medio
  hueco de la línea del ataque.
- Si mantienes pulsada Z o X, el ataque se repite sin parar. Al soltarla solo termina el
  que ya había empezado.
- Ningún ataque daña los muros ni los atraviesa.

## Cofres del tesoro

- Hay **5 cofres** repartidos al azar, separados entre sí y lejos de donde empiezas si hay
  sitio. Siempre se puede llegar a todos.
- Se abren solos al acercarte. Verlos de lejos no basta, y en el aire tampoco se abren.
- Cada uno te devuelve **20 puntos de vida** al abrirlo, sin pasar de 100.
- Son sólidos, como un muro, también abiertos: no se pueden atravesar, y paran el salto y
  los ataques. Pero nunca cortan el paso: se arriman a la
  pared y queda sitio para rodearlos.
- «Tesoros 2 de 5» indica los que llevas: arriba a la izquierda en 3D, y en el título de la
  ventana en 2D.
- Acabar con los enemigos no termina la partida. Puedes esquivarlos.

## Comida y bebida

- Hay **10 objetos** repartidos al azar: hogazas de pan y cálices. Cada uno devuelve
  **5 puntos de vida**.
- Se recogen al pasar por encima, y desaparecen. En el aire no se recogen.
- Con la vida completa se quedan en su sitio, para cuando te hagan falta.
- En 3D, un número verde indica la vida que has recuperado.

## Enemigos

| | Tú | Cada enemigo |
|---|---|---|
| Vida | 100 | 50 |
| Daño por golpe | 10 (la onda, toda la vida) | 5 |
| Aguanta | 20 golpes | 5 golpes o 1 onda |

- Aparecen al azar, lejos de ti si hay sitio.
- Te descubren cuando estás a **8 huecos de camino** o menos. Cuentan los huecos que
  tendrían que andar, no la línea recta: detrás de una pared puedes estar a salvo.
- Entonces te persiguen y golpean cuando están a tu lado, más o menos cada segundo.
- Solo atacan **dos a la vez** como máximo (se cambia con `atacantes`). Los demás esperan cerca, y uno ocupa el puesto
  cuando un atacante muere o se queda atrás.
- Al morir caen al suelo y desaparecen a los 3 segundos. Mientras, no estorban.
- La vida se recupera con los cofres, la comida y la bebida.

### Hechiceros

Van de **morado** y atacan de lejos. Hay 3, además de los otros enemigos (se cambia con
`hechiceros`).

- Tienen **30 de vida**: aguantan 3 golpes o 1 onda.
- Cuando te ven a menos de 5 huecos y medio, preparan una **bola de energía** durante casi un
  segundo y te la lanzan. Quita **10 puntos de vida**.
- La bola va recta hacia donde estabas al lanzarla. Para librarte, apártate, ponte detrás de
  un muro o de un cofre, o salta: en 3D pasa por debajo de ti.
- También puedes **deshacerla** con un golpe a tiempo o con la onda.
- La onda llega un poco más lejos que ellos: puedes alcanzarlos sin acercarte.
- Si te acercas, se alejan. Un golpe mientras preparan la bola les corta el conjuro.
- No esperan turno: pueden lanzar varios a la vez, aunque otros enemigos te estén golpeando.

La barra sobre cada enemigo es la vida que le queda: verde, amarilla y roja. En 3D, tu
vida, tu energía y los enemigos que faltan se ven arriba a la izquierda. En 2D, tus dos
barras (arriba la vida y debajo la energía) van sobre el
personaje y las cifras están en el título de la ventana.

## Oscuridad y antorchas

- Empiezas a oscuras y ves hasta 6 huecos a tu alrededor. Los muros tapan la vista.
- Lo que ya has descubierto se queda en penumbra, pero ahí **no se ven los enemigos**.
- Las antorchas de las paredes se encienden al pasar por delante y siguen encendidas el
  resto de la partida. Iluminan la pared dos huecos a cada lado.
- En las zonas iluminadas por antorchas sí se ven los enemigos, aunque estés lejos.
  También sirven para saber por dónde has pasado.

## Minimapa (solo en 3D)

Arriba a la derecha se va dibujando el laberinto a medida que lo descubres:

- La **flecha azul** eres tú, y apunta hacia donde miras.
- Los **cuadrados dorados** son los cofres que has visto. Al abrirlos se apagan.
- Los **puntos verdes** son la comida y los cálices que has visto y no has recogido.
- Los **puntos rojos** son los enemigos que tienes a la vista. Los que no ves no salen.
  Los hechiceros son **morados**.
- Lo que ves en ese momento está más claro, y las zonas con antorcha encendida, en tono
  cálido.
- Si giras la cámara, el mapa gira con ella a cuartos de vuelta: «arriba» es lo mismo en
  los dos.

Se quita con `minimapa = no`.

## Varios mapas

Si en `plantilla` hay una lista de laberintos, se juegan uno tras otro:

- Al abrir el último cofre de un mapa, un segundo después se carga el siguiente. No hay que
  pulsar nada.
- En cada mapa empiezas en el centro, con la vida y la energía completas.
- «Mapa 1 de 3» indica por cuál vas: bajo los tesoros en 3D, y en el título de la ventana en
  2D.
- Si pierdes, repites el mapa en el que estás, no la lista entera.
- La «Victoria» llega al completar el último.

## Final de la partida

Aparece «Victoria» o «Game Over», con dos opciones:

- **1 - Continuar:** otra partida en el mismo laberinto, con la vida completa, cofres,
  comida y enemigos en sitios nuevos, el mapa a oscuras y las antorchas apagadas.
  Si has completado una lista de mapas, vuelves al primero.
- **2 - Cerrar programa.**

En 3D también puedes pulsar los botones con el ratón. Si juegas sin cofres, se gana al
acabar con los enemigos; y si tampoco hay enemigos, la partida no termina: sales con Esc.

## Consejos

- Con poca vida, busca en el minimapa los puntos verdes que dejaste atrás.
- No hace falta pelear con todos: lo que cuenta son los cofres.
- Si ves un cofre y no puedes ir ahora, queda marcado en el minimapa.
- Ataca de lejos: en un pasillo recto, la onda llega antes que ellos.
- Con un hechicero cerca, ve de esquina en esquina: sin verte no puede lanzarte nada.
- No gastes la onda en un solo enemigo si puedes con él a golpes: tarda en recargarse.
- Si te persiguen varios en fila, espera a que se alineen y lanza una sola onda.
- Con un enemigo pegado, Z es más rápido, pero necesitas 5 golpes. Saltar por encima de
  él te da un respiro.
- Usa los pasillos sin iluminar como señal de que aún no los has recorrido.
