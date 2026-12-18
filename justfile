push message:
    git add .
    git commit -m "{{message}}"
    git push --set-upstream burrow staging
    