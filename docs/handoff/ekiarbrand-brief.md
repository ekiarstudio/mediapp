# Encargo para EkiarBrand: nueva app de escritorio y vía de apoyo

**De:** proyecto Mediapp (app de escritorio, en planificación)
**Para:** proyecto EkiarBrand (web ekiarstudio.com, tienda, marca)
**Fecha:** 2026-12-13
**Estado:** pendiente de enviar. Las decisiones marcadas como abiertas son de los dueños del estudio.

Este documento se entiende solo, sin acceso al repositorio de la app.

## Qué es el proyecto

Una app de escritorio de Ekiar Studio para transformar imágenes, vídeo y
animaciones arrastrando y soltando: convertir formatos, cambiar velocidad,
silenciar, recortar, pasar vídeo a GIF o WebP animado, reducir colores,
escalar con IA en local. El resultado se guarda junto al original con un
nombre predecible y el original nunca se toca. Después crece hacia recetas
guardadas, proyectos, estilos y personajes reutilizables y flujos de IA
(ComfyUI en local y servicios en la nube).

- **Nombre:** sin decidir. "Mediapp" es solo el nombre en clave. No publicar
  nada con ese nombre.
- **Estado:** planificación y especificaciones. Todavía no hay código ni fecha.
- **Plataformas:** Windows primero; macOS y Linux después.
- **Código abierto:** sí. Licencia propuesta, sin aprobar: GPL-3.0-or-later.
  El nombre, el logo y la mascota siguen siendo marca del estudio.
- **Maquetas** (artefactos privados de los dueños):
  - Dirección elegida, parte 2: https://claude.ai/artifact/A6w48xVBe5zU2MG3P2meb4
  - El pad explicado: https://claude.ai/artifact/PrUJi3L53p393WMssKycb9

## Qué se pide

### 1. Incluir el proyecto en ekiarstudio.com

Preparar la ficha del proyecto en la sección de proyectos, en español e
inglés, como borrador hasta que haya nombre. Estado "en desarrollo". Debe
tener sitio para: descripción corta, capturas (de momento, las maquetas),
enlace al repositorio de GitHub cuando exista, y el botón de apoyo.

### 2. Explorar y recomendar la plataforma de apoyo

Lo que quieren los dueños, por orden de importancia:

1. **Que la plataforma cargue con el papeleo.** Que actúe como vendedor ante
   el comprador (merchant of record): cobra, calcula y liquida el IVA y los
   impuestos de cada país, emite los recibos, y gestiona devoluciones, fraude
   y contracargos. El estudio solo recibe pagos de la plataforma.
2. **Riesgo mínimo** para el estudio: sin obligaciones fiscales en otros
   países, sin custodia de datos de tarjeta, con cobro en euros en España.
3. **Comisión baja**, contando todo: comisión de plataforma, pasarela de pago,
   cambio de divisa y coste de retirada. Calcularla sobre un pago de 10 EUR y
   otro de 25 EUR.
4. **Paga lo que quieras con mínimo** (idea inicial: unos 10 EUR).
5. Entrega de un instalador (archivo de 100 a 300 MB) o de un enlace de
   descarga, y posibilidad de actualizarlo.
6. Deseable: apoyo recurrente opcional, página en español e inglés, y que la
   plataforma pueda cambiarse más adelante sin perder a los compradores.

Candidatas que mirar como mínimo: Polar, Lemon Squeezy, Paddle, Gumroad,
Payhip, itch.io, Ko-fi, GitHub Sponsors, Open Collective, y Shopify si el
estudio ya tiene o quiere tienda propia. Para cada una: si es vendedor ante el
comprador o no, comisión real, si admite mínimo en paga lo que quieras, cómo y
cuándo paga a una cuenta española, y qué riesgos tiene.

Entregable: una recomendación con una primera opción y una de reserva, con las
cifras y las fuentes con fecha.

### 3. Un solo destino para apoyar

La web, GitHub y la propia app deben llevar al mismo sitio. Propuesta:

- Una dirección estable en el dominio del estudio, por ejemplo
  `ekiarstudio.com/apoyar/<proyecto>`, que redirige a la página de pago de la
  plataforma elegida. Así se puede cambiar de plataforma sin tocar la app ni
  GitHub.
- El botón "Sponsor" de GitHub apunta a esa dirección (archivo `FUNDING.yml`
  con una URL propia). Lo añade el proyecto de la app cuando exista la
  dirección.
- La app enlaza a la misma dirección desde su pantalla "Acerca de".

### 4. Textos

Texto corto de la página de apoyo, en español e inglés: qué es la app, que es
de código abierto, a qué se destina el dinero y qué recibe quien paga.

## Decisiones abiertas de los dueños

**Qué se cobra exactamente.** Tres modelos posibles; la página y la plataforma
dependen de cuál se elija:

- **A. Instalador oficial de pago.** El código es libre en GitHub. El
  instalador firmado y con actualizaciones se descarga desde la tienda, paga
  lo que quieras desde el mínimo. Quien quiera puede compilarlo gratis.
- **B. Instalador gratis, apoyo voluntario.** La descarga es libre. La página
  de la tienda es una compra de "apoyo" sin mínimo obligatorio para usar la app.
- **C. Instalador gratis, extras de pago.** Quien apoya recibe algo más:
  versiones anticipadas, paquetes de recetas o flujos, su nombre en la app.

**Venta o donación.** En los tres modelos el pago es la venta de un producto
digital a través de la plataforma, no una donación. Si eso cambia algo para
los impuestos del estudio lo tiene que confirmar la gestoría; este encargo no
es asesoramiento fiscal.

## Qué devuelve EkiarBrand al proyecto de la app

- La dirección estable de apoyo.
- La dirección de la ficha del proyecto en la web.
- La plataforma elegida y el modelo (A, B o C) que los dueños aprueben.

## Notas de la exploración previa

Primera comparación hecha desde el proyecto de la app el 2026-12-13, leyendo
las páginas de precios y condiciones de cada plataforma. Es un punto de
partida: EkiarBrand debe comprobar las cifras antes de recomendar, sobre todo
las marcadas como "sin comprobar".

Cómo leer los costes: comisiones sobre un pago bruto de 10 EUR y de 25 EUR con
tarjeta de un consumidor de la UE, sin contar el IVA. Los importes fijos en
dólares se han pasado a euros a 1 EUR = 1,082 USD (cambio leído una sola vez,
aproximado).

### Cuatro hallazgos que cambian el planteamiento

1. **Lemon Squeezy queda descartada.** Su web dice que ya no admite altas y
   que cierra el 31 de marzo de 2027.
2. **Stripe tiene ya un servicio de vendedor ante el comprador**, Managed
   Payments, disponible para empresas en España desde abril de 2026. Es el más
   barato de los completos y admite que el comprador elija el precio.
3. **Polar subió precios**: las cuentas creadas desde el 27 de mayo de 2026
   pagan 5 % + 0,50 USD.
4. **Polar, Paddle y Stripe Managed Payments prohíben las donaciones.** La
   página de pago tiene que ser la venta de algo (el instalador o una "edición
   de apoyo"), no un donativo. Esto afecta al modelo B de arriba: aunque el
   instalador sea gratis en otro sitio, lo que se paga debe entregar algo.

### Comparación

| Plataforma | ¿Vendedor ante el comprador? | Coste sobre 10 / 25 EUR | Paga lo que quieras con mínimo | Entrega | Cobro en España |
|---|---|---|---|---|---|
| Stripe Managed Payments | Sí, en más de 80 países | 0,75 / 1,50 (tarjeta estándar del EEE); 0,92 / 1,91 (fuera del EEE) | Sí, solo en pago único | No aloja archivos ni claves; redirige a una dirección de descarga (sin comprobar en este modo) | En EUR, gratis, mínimo 1 EUR |
| Polar | Sí | 1,11 / 2,09, más comisiones de retirada (0,5 a 1 %) | Sí, también en recurrente | Descargas, claves de licencia, acceso a repositorio; botón propio en GitHub | Saldo en USD, retirada manual |
| Paddle | Sí | 0,96 / 1,71 | No de forma nativa | Sin comprobar | Mensual, mínimo 100 EUR |
| Gumroad | Sí, desde 2025 | 2,03 / 3,96 | Sí | Aloja archivos | En EUR; retención de 7 días (sin comprobar) |
| Payhip | Parcial: solo el IVA digital de UE y Reino Unido; el cobro va por el Stripe o PayPal del estudio | 0,90 / 1,88 (plan gratuito) | Sí, no en suscripciones | Entrega de archivos | Directo a la cuenta propia de Stripe o PayPal |
| itch.io | Solo en el modo "cobra itch.io" | 1,57 / 3,50 con reparto del 10 %; 0,57 / 1,00 con 0 % (sin comprobar) | Sí (sin comprobar) | Aloja archivos | A petición; comisiones sin comprobar |
| Ko-fi | No | 0,40 / 0,63 a 0,90 / 1,88 | Sí, en la tienda | Artículos digitales | Directo a la cuenta propia |
| GitHub Sponsors | No | 0 / 0 desde cuentas personales | Niveles e importe libre; no entrega instalador | Ninguna | Por Stripe Connect; divisa sin comprobar |
| Open Collective | No; el dinero es del anfitrión fiscal | 1,00 / 2,50 como mínimo, más pasarela | Importe libre | Ninguna | Solo facturando al anfitrión |
| Shopify | No | 0,51 / 0,83 más 24 a 32 EUR al mes | Requiere una app (sin comprobar) | Requiere una app | Shopify Payments |

Sobre las dos que mencionaron los dueños:

- **Payhip** no quita todo el papeleo: se hace cargo del IVA digital de la UE
  y Reino Unido, pero el estudio sigue siendo quien cobra, y quien atiende
  devoluciones y contracargos. Sus propias páginas se contradicen sobre los
  impuestos de Estados Unidos.
- **Shopify** no es vendedor ante el comprador: calcula los impuestos, pero el
  estudio se registra, declara y responde. Además tiene cuota mensual.

### Orden provisional

1. **Stripe Managed Payments**, con un enlace de pago de precio libre y mínimo
   de 10 EUR. El más barato de los completos, cobro en euros sin mínimo
   apreciable y poco riesgo de que la plataforma desaparezca. A cambio: no
   aloja el instalador (se descarga desde GitHub Releases o una página
   propia), el precio libre no vale para pagos recurrentes, la página de pago
   lleva la marca de Stripe y hay una revisión de admisión.
2. **Polar.** La más completa para código abierto (descargas, claves, precio
   libre también en recurrente, botón nativo en GitHub), unos 3 o 4 puntos más
   cara, con saldo en dólares y retiradas manuales.
3. **Gumroad** como reserva sin integración: cumple todo hoy, pero se queda
   alrededor del 20 % de un pago de 10 EUR. Paddle sería la alternativa si se
   cambia el precio libre por niveles fijos.

### Sin comprobar

- Si la revisión de admisión de Stripe Managed Payments acepta a un estudio
  nuevo de dos personas, y si la redirección tras el pago funciona en sus
  enlaces.
- La tarifa de Stripe para tarjetas "premium" del EEE (2,8 % + 0,25 EUR, que
  dejaría el coste en 0,88 / 1,83).
- El margen de cambio de USD a EUR en las retiradas de Polar.
- Las cifras de Gumroad, itch.io y Ko-fi: sus páginas de ayuda no se pudieron
  leer completas y vienen de extractos.
- Experiencias reales de cuentas bloqueadas o pagos retenidos: no se encontró
  nada fiable de 2026 para ninguna plataforma.

### Fuentes (consultadas el 2026-12-13)

- Stripe: https://stripe.com/es/managed-payments/pricing ·
  https://docs.stripe.com/payments/managed-payments/eligibility ·
  https://docs.stripe.com/payments/managed-payments/use-payment-links ·
  https://stripe.com/es/payments/pricing
- Polar: https://polar.sh/docs/merchant-of-record/fees ·
  https://polar.sh/docs/merchant-of-record/payouts ·
  https://polar.sh/docs/merchant-of-record/acceptable-use
- Paddle: https://www.paddle.com/pricing ·
  https://www.paddle.com/help/start/intro-to-paddle/what-am-i-not-allowed-to-sell-on-paddle
- Lemon Squeezy: https://www.lemonsqueezy.com/pricing
- Gumroad: https://gumroad.com/pricing
- Payhip: https://payhip.com/pricing · https://payhip.com/eu-vat ·
  https://help.payhip.com/article/174-taxes-for-digital-products
- itch.io: https://itch.io/docs/creators/payments
- Ko-fi: https://help.ko-fi.com/hc/en-us/articles/10792069957661-How-Tax-Works-on-Ko-fi
- GitHub Sponsors: https://docs.github.com/en/sponsors/receiving-sponsorships-through-github-sponsors/tax-information-for-github-sponsors ·
  https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/displaying-a-sponsor-button-in-your-repository
- Open Collective: https://docs.oscollective.org/how-it-works/fees
- Shopify: https://www.shopify.com/es/precios ·
  https://help.shopify.com/manual/taxes/tax-on-digital-products
