# Guía de Contribución

[Español](#español) | [English](#english)

## Español

¡Gracias por tu interés en contribuir al BlackHill Authenticator Agent!

Mantén la arquitectura sencilla: Rust gestiona Polkit y Python/PyGObject toda
la interfaz GTK4. Evita modernizaciones innecesarias sin impedir correcciones
ni actualizaciones de seguridad necesarias.

## Normas de Código

### Rust

```bash
# Formato
cargo fmt

# Linting
cargo clippy --all-targets --all-features

# Type checking
cargo check

# Tests
cargo test
```

### Estilo

- Seguir estándares de Rust 2024
- Usar nombres descriptivos en inglés
- Máximo 100 caracteres por línea (preferido)
- Comentar solo código no obvio
- Usar comentarios de documentación (`///`) para items públicos

### Commits

- Usar mensajes descriptivos en inglés
- Incluye `Co-authored-by` si es aplicable
- Formato: `type(scope): description`
  - `feat`: Nueva característica
  - `fix`: Corrección de bug
  - `docs`: Cambios de documentación
  - `refactor`: Reorganización de código
  - `test`: Adiciones de tests
  - `chore`: Cambios de configuración

Ejemplo:
```
feat(ui): add GTK4 dialog styling

- Add custom CSS for BlackHill branding
- Implement theme switching
- Improve accessibility

Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>
```

## Proceso de Desarrollo

### 1. Setup local

```bash
git clone https://github.com/NinShuL89/BlackHill-Authenticator-Agent.git
cd BlackHill-Authenticator-Agent
cargo build
```

### 2. Crear rama de feature

```bash
git checkout -b feature/descripcion-corta
```

Convenciones de nombres:
- `feature/` - Nuevas características
- `fix/` - Correcciones de bugs
- `docs/` - Cambios de documentación
- `refactor/` - Reorganización sin cambios de funcionalidad

### 3. Desarrollo

```bash
# Durante desarrollo
cargo check
cargo clippy --all-targets --all-features
cargo test

# Antes de commit
cargo fmt
cargo test --all
```

### 4. Testing

```bash
# Tests unitarios
cargo test

# Prueba del diálogo GTK con pantalla virtual
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests::python_gtk_prompt_returns_cancellation_to_rust -- --ignored
xvfb-run -a cargo test ui::tests::dropping_python_prompt_closes_its_window -- --ignored

# Check de compilación sin features
cargo check --no-default-features

# Full check
cargo check --all-targets --all-features
cargo clippy --all-targets --all-features
```

### 5. Documentación

- Actualiza README.md si hay cambios en interfaz
- Actualiza CHANGELOG.md con cambios nuevos
- Agrega doc comments a nuevas funciones públicas
- Mantén DEVELOPMENT.md actualizado

### 6. Pull Request

1. Push a tu rama
2. Abre PR con descripción clara
3. Link issues relacionados
4. Espera review

## Áreas de Desarrollo Activo

### v0.2.0 (Actual)

- **UI GTK4**: Integración con agent, styling, testing
- **Integración**: Agente Polkit en Rust e interfaz GTK4/PyGObject en Python
- **Docs**: Mejorar documentación de API interna
- **Tests**: Cobertura de tests unitarios

### v0.3.0+

- Caché seguro de sesiones
- Gestores de contraseñas
- Métricas y monitoreo
- Traducción a múltiples idiomas

## Reporte de Issues

### Bugs

Incluye:
- Pasos para reproducir
- Comportamiento esperado
- Comportamiento actual
- Versión de BlackHill (consulta `Cargo.toml`)
- Entorno (distro, desktop, etc.)
- Logs relevantes

### Features

Describe:
- El problema que resuelve
- Comportamiento esperado
- Casos de uso
- Implementación sugerida (si aplica)

## Código de Conducta

- Sé respetuoso con otros contribuidores
- Mantén discusiones constructivas
- Foca en el código, no en la persona
- Reporta comportamiento inapropiado

## Preguntas

- Abre una issue con tag `question`
- Participa en discusiones
- Revisa documentación existente

## Licencia

Las contribuciones están bajo GNU GPL-3.0-or-later.

---

¡Feliz contribuyendo! 🚀

## English

Thank you for your interest in contributing to BlackHill Authenticator Agent!

Keep the architecture simple: Rust handles Polkit and Python/PyGObject owns
the entire GTK4 interface. Avoid unnecessary modernization while allowing
necessary fixes and security updates.

### Code standards

#### Rust

```bash
# Format
cargo fmt

# Lint
cargo clippy --all-targets --all-features

# Check types
cargo check

# Run tests
cargo test
```

#### Style

- Follow Rust 2024 standards.
- Use descriptive names in English.
- Prefer a maximum of 100 characters per line.
- Comment only non-obvious code.
- Use documentation comments (`///`) for public items.

#### Commits

- Use descriptive messages in English.
- Include `Co-authored-by` when applicable.
- Use `type(scope): description`:
  - `feat`: New feature
  - `fix`: Bug fix
  - `docs`: Documentation changes
  - `refactor`: Code reorganization
  - `test`: Tests
  - `chore`: Configuration changes

Example:

```text
feat(ui): add GTK4 dialog styling

- Add custom CSS for BlackHill branding
- Implement theme switching
- Improve accessibility

Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>
```

### Development process

#### 1. Local setup

```bash
git clone https://github.com/NinShuL89/BlackHill-Authenticator-Agent.git
cd BlackHill-Authenticator-Agent
cargo build
```

#### 2. Create a feature branch

```bash
git checkout -b feature/short-description
```

Branch naming conventions:

- `feature/`: New features
- `fix/`: Bug fixes
- `docs/`: Documentation changes
- `refactor/`: Reorganization without behavior changes

#### 3. Development

```bash
# During development
cargo check
cargo clippy --all-targets --all-features
cargo test

# Before committing
cargo fmt
cargo test --all
```

#### 4. Testing

```bash
# Unit tests
cargo test

# GTK dialog test with a virtual display
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests::python_gtk_prompt_returns_cancellation_to_rust -- --ignored
xvfb-run -a cargo test ui::tests::dropping_python_prompt_closes_its_window -- --ignored

# Check without default features
cargo check --no-default-features

# Full check
cargo check --all-targets --all-features
cargo clippy --all-targets --all-features
```

#### 5. Documentation

- Update README.md for interface changes.
- Add new changes to CHANGELOG.md.
- Add documentation comments to new public functions.
- Keep DEVELOPMENT.md up to date.

#### 6. Pull request

1. Push your branch.
2. Open a pull request with a clear description.
3. Link related issues.
4. Wait for review.

### Active development areas

**v0.2.0:** GTK4 UI integration, styling and testing; integration of the Rust
Polkit agent with the Python GTK4/PyGObject interface; internal API documentation; and
unit tests.

**v0.3.0+:** secure session caching, password managers, metrics and monitoring,
and translations.

### Reporting issues

For bugs, include:

- Steps to reproduce
- Expected and actual behavior
- BlackHill version (see `Cargo.toml`)
- Environment (distribution, desktop, etc.)
- Relevant logs

For feature requests, describe the problem, expected behavior, use cases, and
suggested implementation if applicable.

### Code of conduct

- Be respectful and keep discussions constructive.
- Focus on the code, not the person.
- Report inappropriate behavior.

### Questions

- Open an issue with the `question` tag.
- Join discussions.
- Check the existing documentation.

### License

Contributions are licensed under GNU GPL-3.0-or-later.

Happy contributing! 🚀
