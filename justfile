push message: 
    git add .
    git commit -m "{{message}}"
    git push --set-upstream burrow staging

run port path: 
    cargo run --package burrow-tunnel --bin burrow -- send -p {{port}} -a {{path}}

test-js:
    node -e 'require("http").createServer((req, res) => { console.log("Hit:", req.method, req.url); res.end("OK"); }).listen(8080, () => console.log("Listening on http://localhost:8080"))'

