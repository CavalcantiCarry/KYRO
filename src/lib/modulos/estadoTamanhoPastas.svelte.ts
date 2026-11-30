// Estado do módulo "Tamanho de pastas" que sobrevive à troca de tela:
// lista de análises (uma por pasta/unidade), qual está aberta e onde se está nela.
import { api } from "$lib/api";

export interface Analise {
  /** id da tarefa = id da análise no back-end */
  id: number;
  raiz: string;
  rotulo: string;
  trilha: { nome: string; indice: number }[];
}

export interface OpcoesTP {
  maxMaiores: number;
  emDiscoPadrao: boolean;
  permitirPermanente: boolean;
  confirmarLixeira: boolean;
}

export const OPCOES_PADRAO: OpcoesTP = {
  maxMaiores: 500,
  emDiscoPadrao: false,
  permitirPermanente: false,
  confirmarLixeira: true,
};

class EstadoTamanhoPastas {
  analises = $state<Analise[]>([]);
  ativaId = $state<number | null>(null);
  opcoes = $state<OpcoesTP>({ ...OPCOES_PADRAO });
  #carregado = false;

  get ativa() {
    return this.analises.find((a) => a.id === this.ativaId);
  }

  async carregarOpcoes() {
    if (this.#carregado) return;
    this.#carregado = true;
    const salvas = await api.configObter<Partial<OpcoesTP>>("tamanho_pastas.opcoes");
    this.opcoes = { ...OPCOES_PADRAO, ...(salvas ?? {}) };
  }

  salvarOpcoes() {
    api.configDefinir("tamanho_pastas.opcoes", $state.snapshot(this.opcoes));
  }

  /** Nova análise; se já existir uma da mesma raiz, ela é substituída. */
  adicionar(id: number, raiz: string, rotulo: string) {
    const chave = raiz.toLowerCase().replace(/\\+$/, "");
    for (const a of this.analises.filter((a) => a.raiz.toLowerCase().replace(/\\+$/, "") === chave)) {
      this.fechar(a.id);
    }
    this.analises.push({ id, raiz, rotulo, trilha: [] });
    this.ativaId = id;
  }

  fechar(id: number) {
    api.tpDescartar(id).catch(() => {});
    const i = this.analises.findIndex((a) => a.id === id);
    if (i < 0) return;
    this.analises.splice(i, 1);
    if (this.ativaId === id) {
      this.ativaId = this.analises[Math.max(0, i - 1)]?.id ?? null;
    }
  }
}

export const tp = new EstadoTamanhoPastas();
