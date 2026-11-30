# KYRO

Hub de utilitários para Windows, feito com **Tauri 2** (Rust) e **Svelte 5**. Cada ferramenta é um módulo no menu lateral.

## Módulos

| Módulo | Status |
|---|---|
| 📁 Tamanho de pastas | beta |
| 🧬 Duplicados | planejado |
| 🧹 Limpeza de disco | planejado |
| ✏️ Renomeador em lote | planejado |
| 📈 Monitor do sistema | planejado |

### 📁 Tamanho de pastas
- Unidades com nome, espaço livre e total; análise de qualquer pasta (inclusive caminhos longos e rede).
- Tamanho lógico e **em disco real** (considera compressão e arquivos na nuvem); hard links contados uma vez; links e junções não são seguidos.
- Várias análises abertas ao mesmo tempo, em abas.
- Ordenação por qualquer coluna, lista dos maiores arquivos.
- Seleção múltipla e menu de contexto: abrir, mostrar no Explorer, copiar caminho/nome, propriedades, remover da lista, Lixeira e exclusão permanente (opcional).

## Requisitos
- Windows 10/11 com WebView2
- Rust (toolchain MSVC) e Visual Studio C++ Build Tools
- Node.js 22+

## Desenvolvimento
```powershell
npm install
npm run tauri dev
```

Testes do back-end:
```powershell
cd src-tauri
cargo test
```

## Gerar executável
```powershell
npm run tauri build
```

## Estrutura
- `src-tauri/src/nucleo/` — serviços comuns: tarefas em segundo plano, configurações, ações do Windows (unidades, Lixeira, abrir, propriedades).
- `src-tauri/src/modulos/` — um arquivo/pasta por módulo + registro em `mod.rs`.
- `src/lib/modulos/` — telas dos módulos; `src/routes/+page.svelte` — layout com menu.

Para adicionar um módulo: crie `src-tauri/src/modulos/<nome>.rs`, registre em `MODULOS` e os comandos em `lib.rs`, e crie a tela em `src/lib/modulos/` registrando-a em `telas` no `+page.svelte`.
