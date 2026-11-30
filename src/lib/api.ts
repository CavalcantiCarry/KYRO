// Ponte tipada entre o front-end e os comandos Rust.
import { invoke } from "@tauri-apps/api/core";

export type StatusModulo = "estavel" | "beta" | "planejado";

export interface ModuloInfo {
  id: string;
  nome: string;
  icone: string;
  descricao: string;
  status: StatusModulo;
}

export interface EventoProgresso {
  id: number;
  fracao: number | null;
  mensagem: string;
}

export type EventoFim =
  | { estado: "concluida"; id: number; resultado: unknown }
  | { estado: "cancelada"; id: number }
  | { estado: "erro"; id: number; mensagem: string };

export interface Unidade {
  raiz: string;
  rotulo: string;
  nome: string;
  sistema_arquivos: string;
  tipo: string;
  total: number;
  livre: number;
}

export type EstadoPasta = "concluido" | "sem-acesso";
export type TipoLink = "simbolico" | "juncao";

export interface FilhoPasta {
  indice: number;
  nome: string;
  caminho: string;
  tamanho: number;
  em_disco: number;
  arquivos: number;
  pastas: number;
  modificado_ms: number;
  estado: EstadoPasta;
  link: TipoLink | null;
  tem_filhos: boolean;
}

export interface VistaPasta {
  caminho: string;
  nome: string;
  tamanho: number;
  em_disco: number;
  arquivos: number;
  pastas: number;
  estado: EstadoPasta;
  arquivos_diretos: number;
  tamanho_diretos: number;
  em_disco_diretos: number;
  filhos: FilhoPasta[];
}

export interface ArquivoGrande {
  caminho: string;
  tamanho: number;
  em_disco: number;
  modificado_ms: number;
}

export interface ResumoVarredura {
  varredura: number;
  raiz: string;
  tamanho: number;
  em_disco: number;
  arquivos: number;
  pastas: number;
  sem_acesso: number;
  segundos: number;
}

export type Alvo = { tipo: "pasta"; indices: number[] } | { tipo: "arquivo"; caminho: string };

export interface ResultadoAcao {
  ok: number;
  erros: string[];
}

export interface AppCatalogo {
  id: string;
  nome: string;
  categoria: string;
  fonte: { tipo: "winget" } | { tipo: "github"; repo: string };
}

export interface Instalado {
  versao: string;
  disponivel: string | null;
}

export interface StatusInstalador {
  winget: string | null;
  /** chave = ID em minúsculas */
  instalados: Record<string, Instalado>;
}

export type EstadoItemInstalador =
  | "aguardando"
  | "instalando"
  | "atualizando"
  | "concluido"
  | "atualizado"
  | "erro";

export interface EventoItemInstalador {
  tarefa: number;
  id: string;
  estado: EstadoItemInstalador;
  mensagem: string;
}

export const api = {
  instCatalogo: () => invoke<AppCatalogo[]>("instalador_catalogo"),
  instStatus: () => invoke<StatusInstalador>("instalador_status"),
  instIniciar: (ids: string[]) => invoke<number>("instalador_iniciar", { ids }),

  modulosListar: () => invoke<ModuloInfo[]>("modulos_listar"),
  configObter: <T>(chave: string) => invoke<T | null>("config_obter", { chave }),
  configDefinir: (chave: string, valor: unknown) => invoke<void>("config_definir", { chave, valor }),
  tarefaCancelar: (id: number) => invoke<void>("tarefa_cancelar", { id }),
  tarefaPausar: (id: number, pausar: boolean) => invoke<void>("tarefa_pausar", { id, pausar }),

  unidadesListar: () => invoke<Unidade[]>("unidades_listar"),
  shellAbrir: (caminho: string) => invoke<void>("shell_abrir", { caminho }),
  shellPropriedades: (caminho: string) => invoke<void>("shell_propriedades", { caminho }),

  exemploIniciar: (duracaoMs: number) => invoke<number>("exemplo_iniciar", { duracaoMs }),

  tpIniciar: (raiz: string, maxMaiores: number) =>
    invoke<number>("tamanho_pastas_iniciar", { raiz, maxMaiores }),
  tpResumo: (varredura: number) => invoke<ResumoVarredura | null>("tamanho_pastas_resumo", { varredura }),
  tpPasta: (varredura: number, caminho: number[]) =>
    invoke<VistaPasta>("tamanho_pastas_pasta", { varredura, caminho }),
  tpMaiores: (varredura: number) => invoke<ArquivoGrande[]>("tamanho_pastas_maiores", { varredura }),
  tpDescartar: (varredura: number) => invoke<void>("tamanho_pastas_descartar", { varredura }),
  tpExcluir: (varredura: number, alvos: Alvo[], permanente: boolean) =>
    invoke<ResultadoAcao>("tamanho_pastas_excluir", { varredura, alvos, permanente }),
  tpRemoverDaLista: (varredura: number, alvos: Alvo[]) =>
    invoke<ResultadoAcao>("tamanho_pastas_remover_da_lista", { varredura, alvos }),
};
