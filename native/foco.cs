// foco.exe: para "O que estou fazendo" da atividade do perfil (docs/spec/tarefa.md).
// Em C# para compilar com o csc.exe que já vem no Windows (.NET Framework 4), sem o Visual Studio: native\build.cmd foco
// Uso: foco.exe                (roda, escreve uma linha e fecha)
//      foco.exe --onde <alvo>  o caminho do .exe aberto com esse nome ("jogo.exe") ou, se o alvo é uma pasta, o do maior processo
//                              aberto de dentro dela; para o ícone do jogo. Vê também os jogos com anticheat, que o Get-Process não vê
// Saída: "<nome do .exe em primeiro plano>\t<ms sem teclado nem mouse>\t<nome do programa>\t<caminho do .exe>\n". O nome é a
// descrição gravada no próprio .exe ("Google Chrome"); o caminho serve para saber se é um jogo da Steam ou de outra loja.
// Nada em primeiro plano (ou sem acesso ao processo): "\t<ms>\t\t". Nunca lê o título da janela.
using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

static class Foco {
  [StructLayout(LayoutKind.Sequential)] struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUTINFO lii);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr janela, out uint pid);
  [DllImport("kernel32.dll")] static extern uint GetTickCount();
  [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint acesso, bool herdar, uint pid);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool QueryFullProcessImageName(IntPtr proc, uint flags, StringBuilder caminho, ref uint tam);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;

  static string Limpo(string s) { return s == null ? "" : s.Replace('\t', ' ').Replace('\r', ' ').Replace('\n', ' ').Trim(); }

  static string Caminho(uint pid) {
    IntPtr proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
    if (proc == IntPtr.Zero) return "";
    var caminho = new StringBuilder(1024);
    uint tam = (uint)caminho.Capacity;
    bool ok = QueryFullProcessImageName(proc, 0, caminho, ref tam);
    CloseHandle(proc);
    return ok ? caminho.ToString() : "";
  }

  static string Onde(string alvo) {
    bool pasta = alvo.IndexOf('\\') >= 0;
    string raiz = alvo.TrimEnd('\\') + "\\", melhor = "";
    long maior = -1;
    foreach (var p in pasta ? Process.GetProcesses() : Process.GetProcessesByName(Path.GetFileNameWithoutExtension(alvo))) {
      if (p.WorkingSet64 <= maior) continue;
      string c = Caminho((uint)p.Id);
      if (c == "" || (pasta && !c.StartsWith(raiz, StringComparison.OrdinalIgnoreCase))) continue;
      melhor = c; maior = p.WorkingSet64;
    }
    return melhor;
  }

  static void Escrever(string linha) {
    var saida = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false));
    saida.Write(linha + "\n");
    saida.Flush();
  }

  static int Main(string[] args) {
    if (args.Length == 2 && args[0] == "--onde") { Escrever(Onde(args[1])); return 0; }
    var lii = new LASTINPUTINFO { cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO)) };
    uint ocioso = GetLastInputInfo(ref lii) ? unchecked(GetTickCount() - lii.dwTime) : uint.MaxValue; // sem a leitura: "parado"
    string nome = "", descricao = "", onde = "";
    uint pid = 0;
    IntPtr janela = GetForegroundWindow();
    if (janela != IntPtr.Zero) GetWindowThreadProcessId(janela, out pid);
    if (pid != 0) {
      onde = Caminho(pid);
      nome = Path.GetFileName(onde);
      try { if (onde != "") descricao = Limpo(FileVersionInfo.GetVersionInfo(onde).FileDescription); } catch { /* sem descrição: fica o nome do arquivo */ }
    }
    Escrever(nome + "\t" + ocioso + "\t" + descricao + "\t" + onde);
    return 0;
  }
}
