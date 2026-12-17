# Changelog

Todos los cambios notables de financeVZ. El formato sigue Keep a Changelog.

## [0.1.105] - 2026-12-17

### Corregido

- Error crítico en la verificación de actualizaciones: `load_update_available` parseaba el `version_name` (ej. "0.2.2") extrayendo solo el parche (2) y lo comparaba contra el `versionCode` de Gradle (ej. 109), por lo que nunca detectaba una versión nueva. Ahora retorna directamente el valor ya validado por `check_update_available`.

## [0.2.3] - 2026-12-17

### Añadido

- Enlace de Ingresos en Home apunta a la nueva página con formulario de registro y historial por día.

## [0.2.1] - 2026-12-17

### Añadido

- Nueva página de Ingresos con botón "Registrar ingreso" que abre un modal con el formulario completo.
- Formulario de ingreso en modal con scroll: moneda, importe, tipo de movimiento, categoría, fecha del ingreso, tasa del dólar con botón de actualizar, nota y evidencia.
- Historial de ingresos por día (estilo tabla) debajo del botón Registrar, con totales diarios.

## [0.2.0] - 2026-12-17

### Añadido

- Nueva página de Gastos con botón "Registrar gasto" que abre un modal con el formulario completo.
- Formulario de gasto en modal: moneda, importe, tipo de movimiento, categoría, fecha del gasto, tasa del dólar con botón de actualizar, nota y evidencia.
- Historial de gastos por día (estilo tabla) debajo del botón Registrar, con totales diarios.

## [0.1.104] - 2026-12-17

### Añadido

- Capa tipo API para control de la app (IA y automatización): `execute_command()` con `AppCommand` para crear cuentas, gastos, ingresos, pagos recurrentes, transferencias y recargas de tarjeta, además de eliminar registros.
- Consultas read-only: `account_count`, `card_count`, `category_count`, `expense_count`, `income_count`, `payment_count`, `account_balance`, `list_categories`, `list_accounts`.

## [0.1.103] - 2026-12-17

### Añadido

- Lista de compras: anota productos, ponles precio al comprar e ingresa todo en gastos de una vez.
- Cada ítem se registra como gasto separado con su categoría, cuenta, fecha e IVA opcional.

## [0.1.102] - 2026-12-16

### Corregido

- Historial: muestra el monto original del movimiento (no el convertido) para evitar desvíos de moneda.

## [0.1.101] - 2026-12-16

### Corregido

- Historial: saldo de cuenta afectada por movimiento, montos en USD y Bs.
- Saldo: al eliminar o editar un gasto con cuenta asignada, se devuelve correctamente el saldo a la cuenta.

## [0.1.99] - 2026-12-16

### Corregido

- Historial: saldo de cuenta afectada y montos en USD y Bs por movimiento.

## [0.1.98] - 2026-12-16

### Añadido

- Pagos: al tocar "Pagar" se abre un modal con el monto precargado (saldo pendiente) que el usuario puede editar antes de confirmar.

## [0.1.97] - 2026-12-15

### Corregido

- Historial: muestra el monto en Bs cuando el gasto/ingreso se registró originalmente en bolívares.

## [0.1.96] - 2026-12-15

### Corregido

- Gastos en efectivo: ahora se debe elegir una cuenta de origen y el saldo se reduce correctamente.

## [0.1.95] - 2026-12-14

### Corregido

- Transferencias: al editar desde el historial, el formulario ahora muestra los datos precargados (antes aparecía vacío).
- Transferencias: cancelar una edición vuelve al Historial de actividad.

## [0.1.94] - 2026-12-14

### Añadido

- Transferencias: editar origen, destino, importe, moneda y fecha.
- Transferencias: eliminar una transferencia (revierte los saldos y lo registra en el historial).

## [0.1.93] - 2026-12-12

### Cambiado

- Lanzador: icono igual al de la web (tres barras menta #2DD4A7 sobre tinta #0F1420).

## [0.1.92] - 2026-12-12

### Cambiado

- Icono de la app: «El punto» más pequeño y centrado en el lanzador (viewport 108×108) y en el logo del header.

## [0.1.90] - 2026-12-12

### Cambiado

- Icono de la app: rediseño «El punto» — una V con un punto abajo («cada centavo cuenta»). Mantiene la paleta (menta #2DD4A7 sobre tinta #0F1420) y el kit de marca (símbolos, lockups, favicons, iconos web).
- Lanzador: vector del icono re-escalado al viewport 108×108 para que no se recorte.
- App: logo del header renderizado con el símbolo «El punto».

## [0.1.89] - 2026-12-12

## [0.1.87] - 2026-12-11

### Corregido

- Inicio: los pagos pendientes muestran también el monto en bolívares.

## [0.1.86] - 2026-12-11

### Añadido

- Inicio: sección “Pagos pendientes” debajo del resumen, con los pagos por fecha más próxima y los que no tienen fecha.

## [0.1.85] - 2026-12-10

### Corregido

- Pagos en bolívares: se conserva el monto original en Bs al crear el pago y se muestra exacto en la lista y la búsqueda (sin redondeo por conversión USD↔Bs ni por cambio de tasa).
- Al pagar o abonar un pago en bolívares, el gasto generado conserva el monto original en Bs cuando corresponde.

## [0.1.84] - 2026-12-08

### Añadido

- Ajustes: formulario para reportar errores o enviar sugerencias por correo (con tipo, descripción y correo de contacto).

## [0.1.83] - 2026-12-08

### Cambiado

- Formularios de **gasto** e **ingreso** simplificados: lo principal queda visible (monto, método/cuenta, categoría, nota) y fecha/tasa/evidencia pasan a “Más opciones”.

## [0.1.82] - 2026-12-08

### Añadido

- Pagos/deudas sin fecha de vencimiento (ej. fiado): quedan pendientes hasta pagarlas/abonarlas.
- Abonar en deudas de fecha única o sin fecha (no solo Cashea).

### Cambiado

- Formulario de pagos simplificado: vencimiento claro (Mensual / Fecha única / Sin fecha) y opciones avanzadas (categoría, nota, tipo) ocultas por defecto.

## [0.1.81] - 2026-12-08

### Añadido

- Modal de “Novedades” al actualizar: se muestra una sola vez por versión y se puede volver a abrir desde Ajustes.
- Restaurar copia: vista previa con resumen (fecha, cuentas, tarjetas, gastos, ingresos) y confirmación antes de reemplazar datos.
- Barra de progreso/estado al restaurar para entender el proceso.

### Corregido

- Restauración de copia más clara y segura (ya no se aplica directo sin confirmar; el archivo seleccionado también pide confirmación).

## [0.1.80] - 2026-12-08

### Corregido

- Importar/restaurar copia por archivo: se asegura el `WebChromeClient` del selector también después de la inicialización de Wry (el fix de 0.1.75 no llegaba a aplicarse).
- Importación de backup: se insertan cuentas y tarjetas antes de movimientos para evitar error de clave foránea al restaurar copias con `account_id`.

### Cambiado

- Inicio: se muestran **las cuentas por separado** con su saldo en el resumen (en lugar de un total único).

## [0.1.75] - 2026-12-08

### Corregido

- Restaurar copia de seguridad desde archivo: el selector de archivo ya entrega el JSON a la app (faltaba `onShowFileChooser` en el WebView).

## [0.1.74] - 2026-12-08

### Añadido

- El saldo de la cuenta vinculada se actualiza al guardar un gasto (resta) o un ingreso (suma); el monto se usa convertido a la moneda de la cuenta.

## [0.1.73] - 2026-12-08

### Añadido

- Selector de cuenta al registrar gasto o ingreso con tipo de movimiento bancario (Banco · Transferencia / Banco · Pago móvil / Mixto); se guarda la cuenta asociada.

### Corregido

- Saldo de cuentas y tarjetas: se muestra en la moneda de cada una (Bs cuando corresponde) en lugar de mostrarse siempre como USD.
- Cuentas y tarjetas: el banco / proveedor ahora va en la línea de abajo del nombre.

## [0.1.71] - 2026-12-08

### Añadido

- Menú tipo abanico radial: la barra inferior pasa de 8 pestañas a 4 principales (Inicio, Reportes, Pagos, Cuentas) más un botón "Más" que despliega un abanico animado con Categorías, Tarjetas, Transferir, Recargar, Buscar e Historial.

## [0.1.70] - 2026-12-07

### Corregido

- Importe de transferencia y recarga: se formatea como moneda al mostrar y guarda dígitos crudos al escribir, igual que gastos e ingresos.

## [0.1.69] - 2026-12-07

### Corregido

- Saldo inicial de cuenta y tarjeta: permite escribir saldo 0 (por ejemplo para una cuenta nueva o una tarjeta sin saldo).

## [0.1.68] - 2026-12-07

### Corregido

- Saldo inicial de cuenta y tarjeta: se formatea como moneda al mostrar y guarda dígitos crudos al escribir, igual que gastos e ingresos.

## [0.1.67] - 2026-12-07

### Corregido

- Saldo inicial de cuenta y tarjeta: se formatea como moneda al mostrar y guarda dígitos crudos al escribir, igual que gastos e ingresos.

## [0.1.66] - 2026-12-07

### Corregido

- Select de banco al crear cuenta: ahora muestra bancos predeterminados (Venezuela, Tesoro, Mercantil, Provincial, Banesco) además de los creados.
- Campo de saldo inicial: permite escribir dígitos crudos sin doble formateo.

## [0.1.65] - 2026-12-07

### Añadido

- Select de banco al crear cuenta: elegir banco existente o escribir uno nuevo ("Otro banco…").
- Select de moneda para cuenta y tarjeta.

## [0.1.64] - 2026-12-05

### Añadido

- Cuentas bancarias: entidades con saldo propio para mover dinero sin registrarlo como gasto.
- Tarjetas / billeteras: saldo recargable (p. ej. Metro de Caracas SuVe).
- Transferencia entre cuentas propias: descuenta de una y suma a la otra; no es un gasto.
- Recarga a tarjeta: carga saldo desde una cuenta; no es un gasto.
- Menú inferior: Cuentas, Tarjetas, Transferir y Recargar.

### Corregido

- Edición de gastos e ingresos: el importe y la tasa se muestran con su valor real al abrir el formulario, sin reformatear dos veces.

## [0.1.63] - 2026-12-04

### Añadido

- Cuotas Cashea: abono parcial en USD o Bs; el saldo pendiente se descuenta y «Pagar» cobra solo el resto.
- Gastos mixtos: un solo gasto dividido entre efectivo y transferencia.

### Corregido

- Edición de gastos e ingresos: el importe y la tasa se muestran con su valor real al abrir el formulario, sin reformatear dos veces.

## [0.1.61] - 2026-11-28

### Corregido

- Build F-Droid: corregido import faltante de `Uri` y stub de `UpdateCheckWorker` sin dependencia `androidx.work`.

### Añadido

- Metadata Fastlane completa para F-Droid: icono, feature graphic y capturas extra en es-ES/en-US.

## [0.1.60] - 2026-11-28

### Añadido

- Pagos mensuales: opción "Último día del mes" (ajusta a 28/29/30/31).
- Pagos mensuales: opción de primer vencimiento "Este mes" o "Siguiente mes".

### Corregido

- Pagos mensuales pagados del mes actual pasan al siguiente periodo en el estado/countdown, en vez de quedar como vencidos mañana.
- Banner de actualización con ancho automático para evitar corte de texto.

## [0.1.59] - 2026-11-28

### Corregido

- Tasa USD/VES: si DolarAPI devuelve una fecha anterior a hoy, se usa el BCV del día actual; se guarda la fecha real de la tasa y se refresca el estado tras actualizar.

## [0.1.58] - 2026-11-28

### Corregido

- Re-release con `version_code` nuevo para que la app detecte la actualización que quita el botón redundante "Ver temas en la web" y aplica los cambios de temas de 0.1.57.

## [0.1.57] - 2026-11-28

### Añadido

- Nuevos temas descargables: 5 variantes de perro, 6 temas panda y 4 temas modernos.
- SVGs de fondo distintos por cada tema de perro y panda.

### Cambiado

- Configuración: se quitó el botón redundante "Ver temas en la web"; queda "Buscar temas" para el catálogo.
- `validate_theme` normaliza claves de variables CSS (`accent` → `--accent`) al validar/instalar temas.

## [0.1.56] - 2026-11-28

### Corregido

- Inyección de `extra_css` en temas descargables: ahora se aplican formas, SVGs y pseudo-elementos de contenedores/botones.

### Cambiado

- Tema Gato rehacho como "Gato neón": oscuro, gatos SVG coloridos, contenedores angulados y botones con orejas/cola.

## [0.1.54] - 2026-11-28

### Cambiado

- Temas por defecto reducidos a Oscuro y Claro; OLED, Sepia, Alto contraste y Estilo commit pasan al catálogo web descargable.

## [0.1.53] - 2026-11-28

### Añadido

- Nuevos temas descargables: Dragon Ball, Naruto, Gato y Perro.
- Soporte `extra_css` en temas descargables para personalizar contenedores/bordes/radios además de colores.

### Cambiado

- Catálogo web y landing actualizados para mostrar los nuevos temas.

## [0.1.52] - 2026-11-28

### Añadido

- Catálogo web de temas (`themes.html` + `themes/catalog.json`) con temas descargables.
- Configuración: buscar/descargar temas desde el catálogo, instalar/quitar temas locales y aplicar CSS de temas instalados.

### Cambiado

- Sistema de temas extensible por `theme_id`, con validación de temas descargados y persistencia local.

## [0.1.51] - 2026-11-28

### Añadido

- Configuración: catálogo local extensible de temas (Oscuro, Claro, OLED negro, Sepia, Alto contraste, Estilo commit) con preview y persistencia.

### Cambiado

- Tema aplicado por `theme_id` con compatibilidad para valores anteriores; bridge/Kotlin actualizados para barras del sistema por tema.

### Eliminado

- Ruta muerta `View::Update`; la actualización queda embebida en Ajustes.

## [0.1.50] - 2026-11-28

### Corregido

- Exportar copia ya abre el selector de guardado de Android (SAF) para elegir carpeta/archivo, en vez de volcar el JSON en pantalla.
- Copias automáticas: se puede crear y exportar, o exportar la última copia guardada en almacenamiento privado.

## [0.1.48] - 2026-11-28

### Corregido

- El banner de actualización ya no muestra versiones obsoletas guardadas en ajustes; al cargar se valida contra la versión instalada y se limpia si ya no aplica.

## [0.1.47] - 2026-11-28

### Cambiado

- **Cambio incompatible**: el identificador de aplicación Android pasa de `com.gato99.financevz` a `com.joseE.financevz`. Las instalaciones anteriores no se actualizan encima; hay que desinstalar/instalar o migrar datos.

### Añadido

- Metadatos fastlane (es-ES/en-US) para distribución en F-Droid.
- `FINANCEVZ_FDROID=1` en `scripts/build-release.sh` genera APK release sin firma del proyecto y sin escribir `updates/`.

## [0.1.46] - 2026-11-27

### Añadido

- La pestaña Actualizar muestra un botón «Activar avisos de actualización» cuando el permiso de notificaciones está desactivado.
- Inicio y Actividad muestran el saldo total y el saldo acumulado después de cada movimiento.

### Corregido

- Los builds Android ya no compilan Kotlin personalizado sobrante de un build anterior cuando `dx build` regenera el proyecto.

## [0.1.45] - 2026-11-27

### Corregido

- La notificación de actualización disponible se cancela automáticamente al abrir la app cuando la versión instalada ya es igual o superior, evitando avisos obsoletos.
- El worker de comprobación de actualizaciones también limpia notificaciones obsoletas cuando detecta que no hay una versión nueva.

## [0.1.44] - 2026-11-27

### Corregido

- El actualizador limpia APKs temporales y cacheados al volver a la app cuando la versión descargada ya fue instalada.
- El botón de buscar/descargar actualización se deshabilita mientras hay una descarga en segundo plano en curso para evitar descargas duplicadas.

## [0.1.43] - 2026-11-27

### Corregido

- El actualizador en Android localiza correctamente el APK descargado aunque DownloadManager lo renombre (por ejemplo `financevz-update-1.apk`), evitando el falso error “El APK descargado no es válido”.

## [0.1.42] - 2026-11-27

### Añadido

- Variante de build F-Droid: `FINANCEVZ_FDROID=1` compila sin auto-actualizador, sin `REQUEST_INSTALL_PACKAGES` y sin WorkManager/notificaciones de actualización; la actualización queda a cargo de la tienda. El build GitHub mantiene el actualizador (`self-update` por defecto).

### Cambiado

- Las horas visibles en el historial de actividad y en el estado de la copia automática usan formato de 12 horas con `a. m.`/`p. m.` en lugar de 24.

### Corregido

- La política de privacidad enumera ahora DolarAPI, BCV y GitHub Releases, que son las únicas conexiones de la app.
- DolarAPI se consulta con verificación TLS normal; el workaround de certificados del BCV queda aislado.
- El actualizador solo acepta URLs `http://` de la red local (localhost, `127.x`, `10.x`, `172.16-31.x`, `192.168.x` o `169.254.x`); para Internet exige `https://`.

## [0.1.40] - 2026-11-26

### Corregido

- Cashea: se puede indicar la **fecha de compra**; las cuotas e inicial se calculan desde esa fecha (cada 14 días), evitando fechas de pago incorrectas al registrar compras pasadas.

## [0.1.39] - 2026-11-26

### Añadido

- Pagos: nuevo método **Tarjeta de crédito** (opción A) con día de corte y día límite de pago; monto variable (puede ser 0).
- Recomendación en fila de tarjeta de crédito: pagar 1 día antes del corte para reportar menor saldo y pagar antes del límite para evitar mora/intereses (orientación general, confirmar con emisor).

## [0.1.38] - 2026-11-26

### Añadido

- La actualización de APK puede descargarse en segundo plano con DownloadManager (notificación y continúa si cierras la app). La instalación sigue siendo manual.

## [0.1.37] - 2026-11-26

### Corregido

- Cashea permite registrar compras con **inicial 0%/0**: no se crea gasto de inicial cuando es 0 y se generan solo las cuotas cada 14 días.

## [0.1.36] - 2026-11-25

### Añadido

- Tarjeta de **Ingresos de este mes** en Inicio, con total en USD, equivalente en Bs y accesos para añadir o ver ingresos.
- Acceso al detalle de movimientos desde Reportes.

### Cambiado

- Los botones de «Últimos gastos» (devolver, editar y eliminar) se muestran en columna, con más espacio entre los datos de cada gasto.

## [0.1.35] - 2026-11-25

### Corregido

- El total mensual en Bs (Inicio/Ingresos) suma los montos originales ingresados en Bs cuando aplica, evitando mostrar redondeos como 20.803,73 en lugar de 20.800,00.

## [0.1.34] - 2026-11-25

### Corregido

- Los montos ingresados en Bs ahora conservan su valor original exacto para mostrarlos y editarlos, evitando redondeos de ida/vuelta Bs→USD→Bs (ej. 20.800,00 Bs).

## [0.1.33] - 2026-11-25

### Corregido

- La tasa automática ahora se obtiene de DolarAPI (`promedio`, dólar oficial) con respaldo del BCV, evitando conversiones Bs→USD con valores desactualizados.

### Añadido

- Refresco automático de la tasa cada 30 minutos mientras la app está abierta, además de la consulta al iniciar.

## [0.1.32] - 2026-11-24

### Cambiado

- El actualizador consulta GitHub Releases por defecto: toma el tag, el asset APK y su SHA-256 de la API pública, sin depender de un servidor local. La instalación sigue siendo manual.
- El campo de URL del servidor local se movió a **Usar un servidor local (opciones avanzadas)**. Con el campo vacío se usa GitHub; borrarlo restablece ese comportamiento.

## [0.1.31] - 2026-11-24

### Añadido

- Tipo de movimiento en ingresos y gastos: Efectivo, Banco · Transferencia, Banco · Pago móvil, Página externa y Otro. Se muestra en los listados y se conserva al editar, devolver o exportar/importar copias.
- Devolución de un gasto desde Inicio y Buscar movimientos: crea un ingreso del mismo importe, fecha, tasa y canal, con la nota «Devolución de …», sin borrar el gasto original.
- Confirmación antes de eliminar un gasto, ingreso o pago desde cualquier vista, con borrado también de la imagen de evidencia del gasto.

### Cambiado

- Los pagos recurrentes pasan su canal al gasto generado; Cashea se registra como Página externa sin perder su esquema de inicial y cuotas.

## [0.1.30] - 2026-11-24

### Añadido

- Botón **Inicio** en el menú inferior, para que no haga falta saber que el logo de la cabecera vuelve al inicio.

## [0.1.29] - 2026-11-24

### Cambiado

- La tasa del dólar se lee directamente del dólar oficial publicado por el BCV, en lugar de DolarAPI, que dejó de actualizarse.

## [0.1.28] - 2026-11-23

### Añadido

- APK firmado publicado en GitHub Releases y página de descarga en GitHub Pages.

## [0.1.26] - 2026-11-22

### Corregido

- El actualizador exige `sha256` en `update.json` (64 caracteres hexadecimales) y rechaza la descarga si falta o no es válido; ya no descarga un APK de respaldo cuando no puede leer el manifiesto.
- El manifiesto se valida antes de transferir el APK, para no descargar un archivo que sería rechazado.

## [0.1.25] - 2026-11-22

### Cambiado

- La hoja de estilos usa `rem` para tamaños, espaciados e iconos; `1px` queda reservado a bordes finos y `999px` a las píldoras.
- El selector de tamaño de texto ajusta directamente el `font-size` de `html` (14 / 16 / 18 px), con lo que escala toda la interfaz con una sola regla.
- El WebView fija `textZoom = 100` para que el tamaño de fuente del sistema no modifique el diseño; el control lo tiene el selector de la app.

## [0.1.23] - 2026-11-22

### Corregido

- La opción de huella siempre aparece en Configuración, incluso antes de activar el PIN, con una explicación de que el PIN es el respaldo.

## [0.1.22] - 2026-11-22

### Añadido

- Vista **Configuración** accesible desde el engranaje de la cabecera; reúne tema, copias, seguridad y tamaño de texto.
- Tema claro además del oscuro, aplicado también a la barra de estado y navegación de Android y recordado entre reinicios.
- Desbloqueo con huella real mediante `BiometricPrompt`, con el PIN como respaldo obligatorio.
- Copia automática local en `backups/` al iniciar y cada 12 horas (intervalo ajustable), con rotación de 3 copias y sin permisos de almacenamiento.

### Cambiado

- La cabecera muestra un engranaje como único acceso a Configuración; se eliminó el enlace duplicado de Inicio.
- Las fechas visibles usan `dd/mm/aaaa`; los campos de fecha siguen guardando ISO internamente.

### Corregido

- Separación visual entre el campo del PIN y el botón **Activar PIN**.

## [0.1.20] - 2026-11-22

### Añadido

- Copia de seguridad completa en JSON (exportar/descargar y restaurar desde archivo o texto), con importación transaccional.
- Edición de gastos e ingresos desde Inicio y desde el buscador.
- Presupuestos mensuales por categoría y gasto real del mes.
- Búsqueda y filtros de movimientos por texto, categoría y rango de fechas.
- Tipo de gasto recurrente general, además de los pagos.
- Visor de evidencia dentro de la WebView.
- Origen y fecha de cada tasa, con historial en Reportes.
- Bloqueo por PIN de 4 dígitos (SHA-256) y tamaño de texto ajustable.
- Verificación SHA-256 del APK descargado por el actualizador.
- Build release firmado (`scripts/setup-keystore.sh` y `scripts/build-release.sh`), CI y documentación.

## [0.1.18] - 2026-11-22

### Cambiado

- El actualizador ya no instala automáticamente: descarga el APK y deja que la persona pulse **Instalar APK descargado**. Así el intent de instalación se ejecuta desde la UI, en el hilo principal de Android.
- El menú inferior ya no incluye la entrada **Inicio**.

### Añadido

- El símbolo de marca de la cabecera es clicable y sirve para volver a **Inicio**.

## [0.1.16] - 2026-11-22

### Añadido

- Botón flotante (FAB) en la interfaz principal.

### Corregido

- Limpieza al iniciar de archivos de actualización: se descarta `financevz.apk` y su `version-code.txt` cuando la versión cacheada ya está instalada, y se borra siempre el descarte `financevz.apk.part`.

## [0.1.15] - 2026-11-22

### Añadido

- Barra de estado y barra de navegación de Android con los colores de la app, iconos claros sobre fondo oscuro.
