fn assignment(line: &str) -> Option<(&str, &str)> {
    let line = line.trim().strip_prefix("export ").unwrap_or(line.trim());
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.trim()))
}

pub fn value(content: &str, key: &str) -> Result<String, String> {
    let mut result = String::new();
    for line in content.lines() {
        let Some((name, value)) = assignment(line) else { continue };
        if name != key { continue; }
        result = if value.starts_with('\'') || value.starts_with('"') {
            let quote = value.chars().next().unwrap();
            let end = value[1..].find(quote).ok_or("多行环境变量请先在客户端编辑，已拒绝覆盖")? + 1;
            value[1..end].to_string()
        } else { value.split('#').next().unwrap_or_default().trim().to_string() };
    }
    Ok(result)
}

pub fn patch(content: &str, pairs: &[(&str, String)]) -> Result<String, String> {
    for (key, value) in pairs {
        self::value(content, key)?;
        if value.contains(['\r', '\n', '\'']) { return Err("环境变量值不能包含换行或单引号".into()); }
    }
    let mut lines: Vec<String> = content.lines().filter(|line| {
        !assignment(line).is_some_and(|(key, _)| pairs.iter().any(|(name, _)| *name == key))
    }).map(str::to_string).collect();
    for (key, value) in pairs { lines.push(format!("{key}='{value}'")); }
    Ok(format!("{}\n", lines.join("\n")))
}
