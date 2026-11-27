# Homebrew cask for Keyknob. This repository doubles as its own tap:
#
#   brew tap kyokulabs/keyknob https://github.com/kyokulabs/keyknob
#   brew install --cask keyknob
#
# `version` and `sha256` are updated by .github/workflows/release-macos.yml.
cask "keyknob" do
  version "0.1.0"
  sha256 :no_check

  url "https://github.com/kyokulabs/keyknob/releases/download/v#{version}/Keyknob_#{version}_universal.dmg"
  name "Keyknob"
  desc "Configurator and knob helper for the AULA F75 Pro keyboard"
  homepage "https://github.com/kyokulabs/keyknob"

  depends_on macos: ">= :big_sur"

  app "Keyknob.app"

  # Keyknob is ad-hoc signed, not notarized (no paid Apple developer account).
  # Without this, macOS refuses to open a downloaded copy.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/Keyknob.app"]
  end

  uninstall quit: "app.keyknob"

  # Keyboard backups and knob settings in ~/Library/Application Support/keyknob
  # are kept on purpose: the first backup is the keyboard's factory state.
  zap trash: [
    "~/Library/Caches/app.keyknob",
    "~/Library/WebKit/app.keyknob",
  ]

  caveats <<~EOS
    Mac-only keys (Command/Option, Globe on the knob press or Caps Lock)
    are applied by Karabiner-Elements:
      brew install --cask karabiner-elements
    Then open Keyknob → Mac keys tab.

    The knob helper needs Accessibility permission (Keyknob → Knob tab → Allow…).
    After an upgrade, turn Keyknob off and on again in
    System Settings → Privacy & Security → Accessibility.
  EOS
end
