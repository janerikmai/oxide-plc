const feedback = document.querySelector("#install-feedback");

for (const command of document.querySelectorAll("#install .command")) {
  const code = command.querySelector("code");
  const button = command.querySelector("button");
  let resetLabel;
  button.hidden = false;
  button.addEventListener("click", async () => {
    clearTimeout(resetLabel);
    try {
      await navigator.clipboard.writeText(code.textContent.trim());
      button.textContent = "Copied";
      feedback.textContent = "Command copied to clipboard.";
    } catch {
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(code);
      selection?.removeAllRanges();
      selection?.addRange(range);
      button.textContent = "Selected";
      feedback.textContent = "Use your keyboard’s copy shortcut to copy the selected command.";
    }
    resetLabel = setTimeout(() => { button.textContent = "Copy"; }, 2_000);
  });
}
