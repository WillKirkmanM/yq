use clap::Parser;
use serde_yaml::Value;
use std::fs::File;
use std::io::{self, Read};
use std::process;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// The query to execute (e.g., '.servers[0].port')
    query: String,

    /// The input YAML file (reads from stdin if omitted)
    file: Option<String>,
}

/// Navigates the YAML tree based on a dot-notation query string
fn navigate<'a>(mut current: &'a Value, query: &str) -> Option<&'a Value> {
    // Treat "." as the root document
    let query = query.trim_start_matches('.');
    if query.is_empty() {
        return Some(current);
    }

    let parts = query.split('.');

    for part in parts {
        // Check if this part contains an array index, e.g., "items[0]"
        if let Some(bracket_start) = part.find('[') {
            if let Some(bracket_end) = part.find(']') {
                let key = &part[..bracket_start];
                let index_str = &part[bracket_start + 1..bracket_end];

                // If there's a key before the bracket (e.g., "items" in "items[0]"), navigate to it
                if !key.is_empty() {
                    current = current.get(key)?;
                }

                // Parse the index and navigate into the array
                if let Ok(index) = index_str.parse::<usize>() {
                    current = current.get(index)?;
                } else {
                    return None; // Invalid index
                }
                continue;
            }
        }

        // Standard object key lookup
        current = current.get(part)?;
    }

    Some(current)
}

fn main() {
    let args = Args::parse();

    // 1. Read input from file or stdin
    let mut input = String::new();
    if let Some(file_path) = args.file {
        if let Err(e) = File::open(&file_path).and_then(|mut f| f.read_to_string(&mut input)) {
            eprintln!("Error reading file {}: {}", file_path, e);
            process::exit(1);
        }
    } else {
        if let Err(e) = io::stdin().read_to_string(&mut input) {
            eprintln!("Error reading from stdin: {}", e);
            process::exit(1);
        }
    }

    // 2. Parse multi-document YAML (handles files with `---` separators)
    let docs: Vec<Value> = serde_yaml::Deserializer::from_str(&input)
        .into_iter()
        .filter_map(|doc| <Value as serde::Deserialize>::deserialize(doc).ok())
        .collect();

    // 3. Apply the query to each document and print the result
    let mut found = false;
    for doc in docs {
        if let Some(result) = navigate(&doc, &args.query) {
            found = true;
            match serde_yaml::to_string(result) {
                Ok(out) => {
                    // serde_yaml adds "---\n" at the beginning, we can strip it for cleaner output
                    let clean_out = out.strip_prefix("---\n").unwrap_or(&out);
                    print!("{}", clean_out);
                }
                Err(e) => eprintln!("Error serializing result: {}", e),
            }
        }
    }

    if !found {
        eprintln!("null");
        process::exit(1); // Exit with error code if the path wasn't found
    }
}