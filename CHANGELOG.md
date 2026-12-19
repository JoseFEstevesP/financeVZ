# Changelog

Todos los cambios notables de financeVZ. El formato sigue Keep a Changelog.

## [0.1.129] - 2026-12-19

### Cambiado

- Inicio · tarjeta «Resumen»: simplificada a solo **Balance** y las **Cuentas**.
- Se quitaron las filas de Ingresos y Gastos de la tarjeta Resumen, pues ya aparecen en la zona superior del ecrán (herói “Gastos de este mes” e “Ingresos de este mes”).
- Cada cuenta muestra su saldo en la moneda nativa y, si es Bs, también su equivalencia en USD.

## [0.1.128] - 2026-12-19

### Cambiado

- Inicio · tarjeta «Resumen»: las cajas pasan a filas de ancho completo y cada monto muestra su equivalencia en la otra moneda (USD ⇄ Bs) con la tasa vigente. Las cuentas en Bs ahora muestran también su valor en USD.
- Si la tasa de cambio no está disponible, cada fila queda solo con su moneda nativa.

## [0.1.127] - 2026-12-19

### Cambiado

- El menú «Más» dejó de ser un abanico radial: ahora es un panel inferior deslizante con los destinos agrupados en secciones (Movimientos y Herramientas), cada uno con icono, etiqueta y descripción.
- La barra inferior resalta mejor la pestaña activa: píldora de fondo, icono a plena opacidad y etiqueta en negrita (el botón «Más» abierto usa el mismo estilo).

## [0.1.126] - 2026-12-19

### Eliminado

- Se eliminó la página «Historial de actividad»: su entrada del menú «Más», el botón de Ajustes y la tarjeta «Más opciones» de Inicio se retiraron. La edición de transferencias ahora se hace desde el historial de la propia página Transferir.

### Cambiado

- Inicio: la tarjeta «Cobros por recibir» ya no se muestra cuando no hay cobros pendientes.
- Inicio: se eliminó la tarjeta «Más opciones».

## [0.1.125] - 2026-12-19

### Cambiado

- Compras: el formulario «Producto / Cantidad» ya no está siempre visible; ahora un botón «Agregar producto» al 100% del ancho abre un modal con el registro. Se cierra solo al agregar el producto correctamente y los errores de validación se muestran dentro del modal.
- La lista de compras, el total estimado y el botón «Ingresar compras en gastos» quedan debajo del botón de registro.

## [0.1.124] - 2026-12-19

### Cambiado

- Recargar: el formulario ya no está siempre visible; ahora un botón «Registrar recarga» al 100% del ancho abre un modal con el registro (cuenta de origen, tarjeta de destino, importe y moneda). Se cierra solo al recargar correctamente y los errores de validación se muestran dentro del modal.
- Recargar: debajo del botón se muestra el historial de recargas agrupado por día, con cuenta → tarjeta, importe (y equivalente en USD si es en bolívares) y nota.

## [0.1.123] - 2026-12-19

### Cambiado

- Transferir: el formulario ya no está siempre visible; ahora un botón «Registrar transferencia» al 100% del ancho abre un modal con el registro (origen, destino, importe, moneda y fecha). Se cierra solo al transferir correctamente y los errores de validación se muestran dentro del modal.
- Transferir: debajo del botón se muestra el historial de transferencias agrupado por día, con origen → destino, importe (y equivalente en USD si es en bolívares), nota, y botones para editar o eliminar cada una.

## [0.1.122] - 2026-12-18

### Cambiado

- Tarjetas: el formulario «Nueva tarjeta» ya no está siempre visible; ahora un botón «Registrar tarjeta» al 100% del ancho abre un modal con el registro (nombre, proveedor, moneda y saldo inicial). Se cierra solo al crear la cuenta correctamente.
- Categorías: los formularios «Nueva categoría», «Nueva categoría de ingreso» y el de presupuestos se retiraron de sus tarjetas; ahora cada lista tiene su propio botón contextual («Nueva categoría», «Nueva categoría de ingreso», «Nuevo presupuesto») que abre su modal. Los errores de validación se muestran dentro de cada modal.
- Las funciones de creación de categoría, categoría de ingreso, tarjeta y presupuesto cierran su modal automáticamente al guardar correctamente.

## [0.1.121] - 2026-12-18

### Cambiado

- Cuentas: el formulario «Nueva cuenta» ya no está siempre visible; ahora un botón «Registrar cuenta» al 100% del ancho abre un modal con el registro (nombre, banco, moneda y saldo inicial). El modal se cierra solo al crear la cuenta correctamente y muestra los errores de validación en su interior.

## [0.1.120] - 2026-12-17

### Añadido

- Al recibir un cobro pendiente ahora se abre un modal con los datos faltantes del ingreso: monto recibido, método, categoría, cuenta de destino (si el método usa cuenta), fecha y nota (precargada con «Cobro: …»).

### Cambiado

- Botones «Registra nuevo pago» y «Registrar por recibir» al 100% del ancho, apilados verticalmente.
- Formulario «Nuevo pago» reordenado: nombre, moneda, importe, método, vencimiento, categoría, nota, crear pago y cancelar.
- Formulario «Por recibir» reordenado: nombre, moneda, monto y nota; se retiró «Cómo te van a pagar» (el método se elige al recibir). Añadido el mensaje de validación, que antes no se mostraba.

## [0.1.119] - 2026-12-17

### Corregido

- Pagos: quedan solo dos botones de registro («Registra nuevo pago» y «Registrar por recibir»). Se eliminó el tercer botón «Registrar pago» duplicado: abría un segundo modal casi idéntico que llamaba a la misma acción pero sin campo «Nombre», por lo que nunca podía guardar (siempre respondía «Escribe el nombre del pago»).

## [0.1.118] - 2026-12-17

### Corregido

- Gastos e Ingresos: al elegir Efectivo, Banco o Transferencia ahora aparece el selector de cuenta («Cuenta de origen» / «Cuenta de destino»). El componente existía pero no se renderizaba en estos formularios, así que la cuenta se guardaba siempre como vacía.

## [0.1.117] - 2026-12-17

### Añadido

- Página de Pagos con dos botones sin iconos: "Registra nuevo pago" y "Registrar por recibir", ambos abren formularios modales (no inline).
- Botón de actualizar: ahora detecta correctamente nuevas versiones comparando version_code numérico.

### Corregido

- Botón "Buscar y descargar": el tag de GitHub, el `versionName` y el `versionCode` quedan alineados (0.1.117 → código 117). Antes el tag `v0.1.110` producía código 110 frente a los 116 instalados, así la app siempre respondía "Ya tienes la última versión instalada".
- `build-release.sh` deriva el `versionCode` de la tercera parte de `VERSION` en lugar de incrementar un contador.
- Modal de "Novedades de la versión": compara version_code en lugar de version_name.
- Clippy: eliminado código muerto y limpiados imports.

## [0.1.109] - 2026-12-17

### Añadido

- Página de Pagos rediseñada con dos botones principales: "Registra nuevo pago" y "Registrar por recibir", ambos con formularios inline en la misma página (no modales).
- Formulario de nuevo pago: moneda, importe, tipo de movimiento, categoría, fecha, tasa del dólar, nota y evidencia.
- Formulario de cobro pendiente: nombre, monto, moneda, método de pago y nota, con lista de cobros pendientes debajo.
- Historial de pagos por día debajo del botón Registrar, con totales diarios.

## [0.1.108] - 2026-12-17

### Corregido

- Modal de "Novedades de la versión": ahora compara el `version_code` (número) en lugar del `version_name` (texto) para detectar si hay una nueva versión. Antes, si el `version_name` no cambiaba de formato, el modal no se mostraba al actualizar.

## [0.1.107] - 2026-12-17

### Añadido

- Página de Pagos rediseñada igual que Gastos e Ingresos: botón "Registrar pago" que abre un modal con formulario completo (moneda, importe, tipo de movimiento, categoría, fecha, tasa del dólar con botón de actualizar, nota y evidencia) y tabla de historial de pagos por día debajo.
- Home: eliminado el botón "Ver ingresos" (ya no es necesario; "+ Añadir ingreso" lleva a la página con historial).

## [0.1.106] - 2026-12-17

### Corregido

- Keystore regenerado y consistente con las variables del `.env` para que todas las firmas futuras usen la misma clave y nunca vuelva a haber un conflicto de firmas.
- Error crítico en la verificación de actualizaciones: `load_update_available` parseaba el `version_name` extrayendo solo el parche y lo comparaba contra el `versionCode` de Gradle, por lo que nunca detectaba una versión nueva. Ahora retorna directamente el valor ya validado por `check_update_available`.

## [0.1.105] - 2026-12-17

### Corregido

- Error crítico en la verificación de actualizaciones: `load_update_available` parseaba el `version_name` (ej. "0.2.2") extrayendo solo el parche (2) y lo comparaba contra el `versionCode` de Gradle (ej. 109), por lo que nunca detectaba una versión nueva. Ahora retorna directamente el valor ya validado por `check_update_available`.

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
- Hora mostrada en formato 12 horas (con AM/PM) en el historial de gastos.

## [0.1.104] - 2026-12-17

### Añadido

- Capa tipo API para control de la app (IA y automatización): `execute_command()` con `AppCommand` para crear cuentas, gastos, ingresos, pagos recurrentes, transferencias y recargas de tarjeta, además de eliminar registros.
- Consultas read-only: `account_count`, `card_count`, `category_count`, `expense_count`, `income_count`, `payment_count`, `account_balance`, `list_categories`, `list_accounts`.
