import React from 'react';
import { X, Shield, Lock, HelpCircle, BookOpen, AlertTriangle } from 'lucide-react';

interface ModalProps {
  isOpen: boolean;
  onClose: () => void;
}

const ModalOverlay: React.FC<{ isOpen: boolean; onClose: () => void; children: React.ReactNode }> = ({ isOpen, onClose, children }) => {
  if (!isOpen) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm transition-opacity">
      <div className="relative w-full max-w-2xl max-h-[85vh] overflow-y-auto bg-zinc-900 border border-zinc-800 rounded-2xl shadow-2xl">
        <button 
          onClick={onClose}
          className="absolute top-4 right-4 p-2 text-zinc-400 hover:text-white hover:bg-zinc-800 rounded-full transition-colors"
        >
          <X className="w-5 h-5" />
        </button>
        {children}
      </div>
    </div>
  );
};

export const SecurityModal: React.FC<ModalProps> = ({ isOpen, onClose }) => {
  return (
    <ModalOverlay isOpen={isOpen} onClose={onClose}>
      <div className="p-8">
        <div className="flex items-center gap-4 mb-6">
          <div className="p-3 bg-blue-500/10 rounded-xl">
            <Shield className="w-8 h-8 text-blue-500" />
          </div>
          <h2 className="text-2xl font-bold text-white">Security Architecture</h2>
        </div>
        
        <div className="space-y-6 text-zinc-300 leading-relaxed">
          <p>
            RIGEL is built with a security-first architecture. Because it operates entirely offline using a local LLM, it fundamentally eliminates the risks associated with cloud-based AI services.
          </p>
          
          <div className="bg-zinc-800/50 p-5 rounded-xl border border-zinc-700">
            <h3 className="text-lg font-semibold text-white mb-2 flex items-center gap-2">
              <Lock className="w-5 h-5 text-blue-400" /> Complete Data Isolation
            </h3>
            <p className="text-sm">
              Your chats, uploaded documents, and embeddings never leave your device. There are no API keys, no cloud telemetry, and no third-party data sharing.
            </p>
          </div>

          <div>
            <h4 className="text-white font-medium mb-2">Key Security Features:</h4>
            <ul className="list-disc pl-5 space-y-2 text-sm text-zinc-400">
              <li><strong className="text-zinc-200">Local Execution:</strong> The inference engine runs inside an isolated subprocess.</li>
              <li><strong className="text-zinc-200">SQLite Encryption Ready:</strong> Your data is stored locally in standard SQLite databases, allowing you to use full-disk encryption like BitLocker or FileVault.</li>
              <li><strong className="text-zinc-200">No Network Ports Exposed:</strong> The Axum server binds tightly to localhost by default, preventing external network access to your UI.</li>
            </ul>
          </div>
        </div>
      </div>
    </ModalOverlay>
  );
};

export const PrivacyModal: React.FC<ModalProps> = ({ isOpen, onClose }) => {
  return (
    <ModalOverlay isOpen={isOpen} onClose={onClose}>
      <div className="p-8">
        <div className="flex items-center gap-4 mb-6">
          <div className="p-3 bg-purple-500/10 rounded-xl">
            <Lock className="w-8 h-8 text-purple-500" />
          </div>
          <h2 className="text-2xl font-bold text-white">Privacy Guarantee</h2>
        </div>
        
        <div className="space-y-6 text-zinc-300 leading-relaxed">
          <p>
            Privacy isn't just a policy here; it is mathematically guaranteed by the architecture. Since you are running a <strong>Portable LLM</strong> on your own hardware, nobody else can see your data.
          </p>
          
          <div className="bg-purple-900/20 p-5 rounded-xl border border-purple-500/20">
            <p className="text-sm italic">
              "We believe that AI should be a tool that empowers you, without forcing you to trade your personal or corporate secrets as the cost of admission."
            </p>
          </div>

          <div>
            <h4 className="text-white font-medium mb-2">Why Local LLMs?</h4>
            <ul className="list-disc pl-5 space-y-2 text-sm text-zinc-400">
              <li><strong className="text-zinc-200">Zero Training on Your Data:</strong> Your inputs are not harvested to train future models.</li>
              <li><strong className="text-zinc-200">Regulatory Compliance:</strong> Since the data stays on your machine, it inherently complies with GDPR, HIPAA, and corporate IP policies.</li>
              <li><strong className="text-zinc-200">Censorship Resistant:</strong> You control the model weights. Nobody can retroactively censor or lobotomize your AI assistant.</li>
            </ul>
          </div>
        </div>
      </div>
    </ModalOverlay>
  );
};

export const HelpCenterModal: React.FC<ModalProps> = ({ isOpen, onClose }) => {
  return (
    <ModalOverlay isOpen={isOpen} onClose={onClose}>
      <div className="p-8">
        <div className="flex items-center gap-4 mb-6">
          <div className="p-3 bg-emerald-500/10 rounded-xl">
            <BookOpen className="w-8 h-8 text-emerald-500" />
          </div>
          <h2 className="text-2xl font-bold text-white">Help Center</h2>
        </div>
        
        <div className="space-y-8 text-zinc-300 leading-relaxed text-sm">
          
          <section>
            <h3 className="text-lg font-semibold text-white mb-3 flex items-center gap-2">
              <HelpCircle className="w-5 h-5 text-emerald-400" /> Getting Started
            </h3>
            <div className="bg-zinc-800/40 rounded-xl p-4 border border-zinc-700/50">
              <ol className="list-decimal pl-5 space-y-2">
                <li>Run <code className="bg-zinc-900 px-1.5 py-0.5 rounded text-emerald-400">RIGEL.bat</code> (Windows) or <code className="bg-zinc-900 px-1.5 py-0.5 rounded text-emerald-400">RIGEL.command</code> (Mac).</li>
                <li>If no model is installed, navigate to the <strong>Models</strong> tab in the sidebar.</li>
                <li>Download a recommended model (e.g., Qwen2.5 1.5B for best memory usage).</li>
                <li>Once downloaded, select it from the dropdown in the chat header.</li>
                <li>Start chatting! Your memory and context works across sessions.</li>
              </ol>
            </div>
          </section>

          <section>
            <h3 className="text-lg font-semibold text-white mb-3">System Requirements</h3>
            <ul className="grid grid-cols-2 gap-4">
              <li className="bg-zinc-800/40 p-3 rounded-lg border border-zinc-700/50">
                <span className="block text-zinc-400 text-xs uppercase mb-1">Minimum RAM</span>
                <span className="text-white font-medium">8 GB</span> (16 GB for 1.5B+ models)
              </li>
              <li className="bg-zinc-800/40 p-3 rounded-lg border border-zinc-700/50">
                <span className="block text-zinc-400 text-xs uppercase mb-1">OS Compatibility</span>
                <span className="text-white font-medium">Windows 10+ / macOS 12+</span>
              </li>
              <li className="bg-zinc-800/40 p-3 rounded-lg border border-zinc-700/50">
                <span className="block text-zinc-400 text-xs uppercase mb-1">Storage</span>
                <span className="text-white font-medium">USB 3.0</span> with ~2GB free space
              </li>
              <li className="bg-zinc-800/40 p-3 rounded-lg border border-zinc-700/50">
                <span className="block text-zinc-400 text-xs uppercase mb-1">Network</span>
                <span className="text-white font-medium">Offline</span> (Internet only needed to download models)
              </li>
            </ul>
          </section>

          <section>
            <h3 className="text-lg font-semibold text-white mb-3 flex items-center gap-2">
              <AlertTriangle className="w-5 h-5 text-amber-400" /> Troubleshooting
            </h3>
            <div className="space-y-3">
              <div className="p-3 bg-amber-500/5 rounded-lg border border-amber-500/20">
                <strong className="text-amber-400 block mb-1">"No model loaded"</strong>
                Open the Models page and download/select a model.
              </div>
              <div className="p-3 bg-amber-500/5 rounded-lg border border-amber-500/20">
                <strong className="text-amber-400 block mb-1">Slow first message</strong>
                Model loading takes about 30 seconds initially depending on your disk speed. Subsequent messages will be fast.
              </div>
              <div className="p-3 bg-amber-500/5 rounded-lg border border-amber-500/20">
                <strong className="text-amber-400 block mb-1">Memory not working</strong>
                Ensure you are using a model larger than 0.5B parameters. Tiny models struggle with complex context retrieval.
              </div>
            </div>
          </section>

        </div>
      </div>
    </ModalOverlay>
  );
};
