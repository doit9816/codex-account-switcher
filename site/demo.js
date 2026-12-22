const fields = {
  name: document.getElementById("name"),
  model: document.getElementById("model"),
  endpoint: document.getElementById("endpoint"),
  apiFormat: document.getElementById("apiFormat"),
  apiKey: document.getElementById("apiKey"),
  nativeLink: document.getElementById("nativeLink")
};

function buildLink() {
  const params = new URLSearchParams({
    name: fields.name.value.trim() || "Demo API",
    endpoint: fields.endpoint.value.trim() || "https://api.example.com/v1",
    apiKey: fields.apiKey.value.trim() || "sk-demo-placeholder",
    model: fields.model.value.trim() || "gpt-5.4",
    apiFormat: fields.apiFormat.value
  });
  fields.nativeLink.value = "codexswitcher://v1/import?" + params.toString();
}

["name", "model", "endpoint", "apiFormat", "apiKey"].forEach((id) => {
  fields[id].addEventListener("input", buildLink);
  fields[id].addEventListener("change", buildLink);
});

document.getElementById("openNative").addEventListener("click", () => {
  window.location.href = fields.nativeLink.value;
});

document.getElementById("copyLink").addEventListener("click", async () => {
  await navigator.clipboard.writeText(fields.nativeLink.value);
  const button = document.getElementById("copyLink");
  button.textContent = "已复制";
  setTimeout(() => { button.textContent = "复制"; }, 1200);
});

buildLink();
