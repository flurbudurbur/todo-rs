pub mod add;
pub mod done;
pub mod list;
pub mod sort;
pub mod start;

pub use add::cmd_add;
pub use done::cmd_done;
pub use list::cmd_list;
pub use sort::cmd_sort;
pub use start::cmd_start;

pub(crate) fn print_incomplete(lines: &[String]) {
    println!("Incomplete tasks:");
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("x ") && !line.trim().is_empty() {
            println!("{:>3}  {}", i + 1, line);
        }
    }
}
