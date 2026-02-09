# AIDR
Artistic Intelligence Data, Rustified.

I rewrote the train data collector in Rust as a practical exercise in learning the language.
I also now ingest the data into QuestDB instead of InfluxDB.
I don't like the way InfluxDB is going with their offerings.
QuestDB is relatively new but promising in terms of features (SQL!) and performance.