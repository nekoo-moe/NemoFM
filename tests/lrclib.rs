#[tokio::test]
#[ignore = "public LRCLIB network probe"]
async fn public_search() {
    let result = nemofm_lyrics::search("Imagine", "John Lennon", "", 187.0, "")
        .await
        .expect("LRCLIB lookup");
    assert!(nemofm_lyrics::rank(&result) >= 2);
}
