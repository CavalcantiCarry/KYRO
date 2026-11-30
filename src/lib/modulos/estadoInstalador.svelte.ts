// Estado do Instalador de apps que sobrevive à troca de tela.
import { listen } from "@tauri-apps/api/event";
import {
  api,
  type AppCatalogo,
  type EstadoItemInstalador,
  type EventoItemInstalador,
  type StatusInstalador,
} from "$lib/api";

class EstadoInstalador {
  catalogo = $state<AppCatalogo[]>([]);
  status = $state<StatusInstalador | null>(null);
  verificando = $state(false);
  erro = $state<string | null>(null);
  selecionados = $state<Set<string>>(new Set());
  tarefaId = $state<number | null>(null);
  itens = $state<Record<string, { estado: EstadoItemInstalador; mensagem: string }>>({});
  #iniciado = false;

  async iniciar() {
    if (this.#iniciado) return;
    this.#iniciado = true;
    await listen<EventoItemInstalador>("instalador:item", ({ payload }) => {
      if (payload.tarefa !== this.tarefaId) return;
      this.itens[payload.id.toLowerCase()] = { estado: payload.estado, mensagem: payload.mensagem };
    });
    this.catalogo = await api.instCatalogo();
    const salvos = (await api.configObter<string[]>("instalador.selecao")) ?? [];
    // Ignora apps que saíram do catálogo.
    const validos = new Set(this.catalogo.map((a) => a.id.toLowerCase()));
    this.selecionados = new Set(salvos.map((s) => s.toLowerCase()).filter((s) => validos.has(s)));
    await this.verificar();
  }

  async verificar() {
    this.verificando = true;
    this.erro = null;
    try {
      this.status = await api.instStatus();
    } catch (e) {
      this.erro = String(e);
    } finally {
      this.verificando = false;
    }
  }

  instalado(id: string) {
    return this.status?.instalados[id.toLowerCase()];
  }

  alternar(id: string) {
    const k = id.toLowerCase();
    const s = new Set(this.selecionados);
    if (s.has(k)) s.delete(k);
    else s.add(k);
    this.definirSelecao(s);
  }

  definirSelecao(s: Set<string>) {
    this.selecionados = s;
    api.configDefinir("instalador.selecao", [...s]);
  }

  async instalar() {
    const ids = this.catalogo.filter((a) => this.selecionados.has(a.id.toLowerCase())).map((a) => a.id);
    this.erro = null;
    this.itens = {};
    try {
      this.tarefaId = await api.instIniciar(ids);
      return this.tarefaId;
    } catch (e) {
      this.erro = String(e);
      return null;
    }
  }
}

export const inst = new EstadoInstalador();
