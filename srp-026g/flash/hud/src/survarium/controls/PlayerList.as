package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.text.TextField;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ListEvent;
   import survarium.constants.TeamSide;
   import survarium.modes.FactionHeader;
   import survarium.modes.MarkedPlaces;
   
   public class PlayerList extends MovieClip
   {
      
      private var _players:Array;
      
      private var _team1:Array;
      
      private var _team2:Array;
      
      private var _team1DP:DataProvider;
      
      private var _team2DP:DataProvider;
      
      private var _playerName:String = "";
      
      private var _autoSizeLists:Boolean = false;
      
      // The Settings' "Hide player scores" (exe patch 83): each team's players by clan, then name (byClanAndName),
      // their score, kills, deaths and rank not shown (PlayerListRenderer asks namesOnly).
      private var _namesOnly:Boolean = false;

      // Free for all (HUD.set_game_type with GAME_MODE_FREE_FOR_ALL; the exe sends the local player as
      // the ally, every other as an enemy): every player on one ranking (byStanding, or names only by
      // byClanAndName), filling the left column before continuing on the right.
      // Other modes keep each team in its own column.
      private var _ranked:Boolean = false;

      // A mission (survarium.mission.MissionTab): the players' own side alone, in the right column, which
      // is higher and wider. The other side's rows would name the people of its story.
      private var _squadOnly:Boolean = false;
      private static const SQUAD_RIGHT:Number = 3;
      private static const SQUAD_ABOVE:Number = 88;
      private static const SQUAD_WIDER:Number = 90;

      // Catch the Battery (HUD.catch_battery_held): each place's held seconds, by the row's id (its
      // place), which rank before the kills and show in each row (`held`, m:ss); null another mode.
      private var _held:Array = null;

      // Arms Race (HUD.arms_race_kills): each place's kills that count for the ladder, 0 to 31, by the
      // row's id, which rank before the kills and show in each row's score column (`ladder`); null
      // another mode.
      private var _ladder:Array = null;

      // A frozen (Freeze Tag) or fallen (a mission) place's row (its id the place) has his name in their
      // colour (PlayerListRenderer).
      private var _marked:MarkedPlaces = MarkedPlaces.NONE;

      // PlayerListz's authored lists each fit ten 30 px rows (twenty match places).
      private static const COLUMN_ROWS:int = 10;

      // Faction Wars (HUD.showTeamFactions): the columns' headers, our team's and the enemy's
      // (headColumns); none before the first match.
      private var _factionHeaders:Array = [];

      public var team1:TextField;
      
      public var team2:TextField;
      
      public var team1list:ScrollingList;
      
      public var team2list:ScrollingList;
      
      public function PlayerList()
      {
         super();
         this.team1list.addEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
         this.team2list.addEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
         if(this.team1 && this.team2)
         {
            this.team1.mouseEnabled = this.team2.mouseEnabled = false;
         }
      }
      
      public function set autoSizeLists(value:Boolean) : void
      {
         _autoSizeLists = value;
         if(this._autoSizeLists)
         {
            this.team1list.height = this.team1list.rowHeight * (this.team1list.dataProvider ? this.team1list.dataProvider.length : 0);
            this.team2list.height = this.team2list.rowHeight * (this.team2list.dataProvider ? this.team2list.dataProvider.length : 0);
         }
      }
      
      public function get autoSizeLists() : Boolean
      {
         return this._autoSizeLists;
      }
      
      public function get namesOnly() : Boolean
      {
         return this._namesOnly;
      }
      
      // A change lays the teams out again, in the other order, their rows drawn again.
      public function set namesOnly(value:Boolean) : void
      {
         if(value == this._namesOnly)
         {
            return;
         }
         _namesOnly = value;
         this.showHeaders(!value);
         if(this._players)
         {
            this.splitTeams();
            this.populateTeams();
         }
      }

      // The colour of a place's name, NaN for the row's own.
      public function markOf(place:int) : Number
      {
         return this._marked.has(place) ? this._marked.colour : NaN;
      }

      // A change draws the rows again.
      public function set marked(places:MarkedPlaces) : void
      {
         if(places == this._marked)
         {
            return;
         }
         _marked = places;
         this.redrawRows();
      }

      private function redrawRows() : void
      {
         for each(var column:DataProvider in [this._team1DP,this._team2DP])
         {
            if(column)
            {
               column.invalidate();
            }
         }
      }

      public function get ranked() : Boolean
      {
         return this._ranked;
      }

      // A change lays the players out again; ranked, the teams' names are not shown.
      public function set ranked(value:Boolean) : void
      {
         _ranked = value;
         this.showTeamNames();
         if(this._players)
         {
            this.splitTeams();
            this.populateTeams();
         }
      }

      // How much wider than authored a row is.
      public function get rowsWider() : Number
      {
         return this._squadOnly ? SQUAD_WIDER : 0;
      }

      public function get squadOnly() : Boolean
      {
         return this._squadOnly;
      }

      // A change moves the right column, whose rows are wider at once (the hud places the list by its
      // width), and lays the players out again.
      public function set squadOnly(value:Boolean) : void
      {
         if(value == this._squadOnly)
         {
            return;
         }
         _squadOnly = value;
         var way:int = value ? 1 : -1;
         for each(var icons:DisplayObject in this.columnIcons(this.team2list))
         {
            icons.x += way * (SQUAD_RIGHT + SQUAD_WIDER);
            icons.y -= way * SQUAD_ABOVE;
         }
         for(var i:int = 0; i < this.team2list.rowCount; i++)
         {
            survarium.controls.PlayerListRenderer(this.team2list.getRendererAt(i)).widen();
         }
         this.team1list.visible = !value;
         this.team2list.x += way * SQUAD_RIGHT;
         this.team2list.y -= way * SQUAD_ABOVE;
         this.showHeaders(!this._namesOnly);
         this.showTeamNames();
         if(this._players)
         {
            this.splitTeams();
            this.populateTeams();
         }
      }

      public function get ladder() : Array
      {
         return this._ladder;
      }

      // A change gives each row its ladder kills and lays the players out again.
      public function set ladder(kills:Array) : void
      {
         _ladder = kills;
         if(this._players)
         {
            this.giveHeld(this._players);
            this.splitTeams();
            this.populateTeams();
         }
      }

      public function get held() : Array
      {
         return this._held;
      }

      // A change gives each row its held time and lays the players out again.
      public function set held(seconds:Array) : void
      {
         _held = seconds;
         if(this._players)
         {
            this.giveHeld(this._players);
            this.splitTeams();
            this.populateTeams();
         }
      }

      // Each of `rows` its place's held seconds (undefined without them: another mode).
      private function giveHeld(rows:Array) : void
      {
         for each(var row:Object in rows)
         {
            row.held = this._held != null && int(row.id) < this._held.length ? this._held[int(row.id)] : undefined;
            row.ladder = this._ladder != null && int(row.id) < this._ladder.length ? this._ladder[int(row.id)] : undefined;
         }
      }

      // The ranking's order, the results screen's (the server's, docs/notes/ffa.md,
      // catch-the-battery.md, arms-race.md): Catch the Battery's held time or Arms Race's ladder kills (none in
      // a free-for-all), then kills,
      // then the score (the row's `rank` carries the score the game counts; it sends no `score`),
      // highest first; then deaths, fewest first; then the player's place in the match (the row's id).
      public static function byStanding(a:Object, b:Object) : int
      {
         var order:int = compare(heldOf(b),heldOf(a));
         if(order == 0)
         {
            order = compare(ladderOf(b),ladderOf(a));
         }
         if(order == 0)
         {
            order = compare(Number(b.kills),Number(a.kills));
         }
         if(order == 0)
         {
            order = compare(Number(b.score),Number(a.score));
         }
         if(order == 0)
         {
            order = compare(Number(b.rank),Number(a.rank));
         }
         if(order == 0)
         {
            order = compare(Number(a.deaths),Number(b.deaths));
         }
         return order != 0 ? order : compare(Number(a.id),Number(b.id));
      }

      // The column that shows a player's row (found by `field`), null for none.
      private function columnOf(field:String, value:*) : DataProvider
      {
         for each(var column:DataProvider in [this._team1DP,this._team2DP])
         {
            if(column)
            {
               for(var i:uint = 0; i < column.length; i++)
               {
                  if(column[i][field] == value)
                  {
                     return column;
                  }
               }
            }
         }
         return null;
      }
      
      // A row's name is "[TAG] name" for a player in a clan (initialize_match makes it so), else the name.
      // Its clan tag, "" for none.
      public static function clanOf(name:String) : String
      {
         var end:int = name.indexOf("] ");
         return name.charAt(0) == "[" && end > 1 ? name.substring(1,end) : "";
      }
      
      // The names-only order: the clans' players by tag, then the players without a clan, then the
      // bots (the server gives them the tag "BOT"); by name inside each, case-insensitive, then by id
      // (one order for equal names: nothing of a player's rank shows).
      public static function byClanAndName(a:Object, b:Object) : int
      {
         var order:int = compare(groupOf(a.name),groupOf(b.name));
         if(order == 0)
         {
            order = compare(clanOf(a.name).toLowerCase(),clanOf(b.name).toLowerCase());
         }
         if(order == 0)
         {
            order = compare(String(a.name).toLowerCase(),String(b.name).toLowerCase());
         }
         return order != 0 ? order : compare(Number(a.id),Number(b.id));
      }
      
      // 0 a clan's player, 1 without a clan, 2 a bot.
      private static function groupOf(name:String) : int
      {
         var clan:String = clanOf(name);
         return clan == "" ? 1 : (clan.toUpperCase() == "BOT" ? 2 : 0);
      }
      
      private static function heldOf(row:Object) : Number
      {
         return row.held == undefined ? 0 : Number(row.held);
      }

      private static function ladderOf(row:Object) : Number
      {
         return row.ladder == undefined ? 0 : Number(row.ladder);
      }

      // A mission's list: the players in their order, then its own men (`body`) by name; their hidden counts place
      // nobody.
      private static function playersByScore(a:Object, b:Object) : int
      {
         return bodiesLast(a,b) || compare(Number(b.score),Number(a.score)) || compare(Number(b.rank),Number(a.rank))
            || compare(Number(b.kills),Number(a.kills)) || compare(Number(b.deaths),Number(a.deaths));
      }

      private static function playersByClanAndName(a:Object, b:Object) : int
      {
         return bodiesLast(a,b) || byClanAndName(a,b);
      }

      private static function bodiesLast(a:Object, b:Object) : int
      {
         if(a.body == true && b.body == true)
         {
            return compare(String(a.name),String(b.name)) || compare(Number(a.id),Number(b.id));
         }
         return int(a.body == true) - int(b.body == true);
      }

      private static function compare(a:*, b:*) : int
      {
         return a < b ? -1 : (a > b ? 1 : 0);
      }
      
      // The columns' headers, the icons over each list.
      private function showHeaders(shown:Boolean) : void
      {
         for each(var icons:DisplayObject in this.columnIcons(this.team1list))
         {
            icons.visible = shown && !this._squadOnly;
         }
         for each(icons in this.columnIcons(this.team2list))
         {
            icons.visible = shown;
         }
      }

      // The icons the timeline puts over a list: of every child but the team names, the two lists and the
      // factions' headers those on the list's side.
      private function columnIcons(list:ScrollingList) : Array
      {
         var icons:Array = [];
         for(var i:int = 0; i < numChildren; i++)
         {
            var child:DisplayObject = getChildAt(i);
            if(child != this.team1 && child != this.team2 && child != this.team1list && child != this.team2list
               && this._factionHeaders.indexOf(child) == -1 && child.x > this.team2list.x == (list == this.team2list))
            {
               icons.push(child);
            }
         }
         return icons;
      }

      // Faction Wars: each column headed by its team's faction (FactionHeader, shown or not by the
      // hud), at the column's left edge on the line of the team's name, over its first row; the
      // teams' names give way to them while they show.
      public function headColumns(ally:FactionHeader, enemy:FactionHeader) : void
      {
         _factionHeaders = [ally,enemy];
         this.head(ally,this.team1list,this.team1);
         this.head(enemy,this.team2list,this.team2);
         this.showTeamNames();
      }

      private function head(header:FactionHeader, column:DisplayObject, title:TextField) : void
      {
         if(header.parent != this)
         {
            addChild(header);
         }
         header.fit(column.width);
         header.x = column.x;
         header.y = title != null ? title.y + (title.height - header.height) / 2 : column.y - header.height;
      }

      // The teams' names: not ranked (a free-for-all), not for a squad alone, nor while the factions head
      // the columns.
      private function showTeamNames() : void
      {
         if(this.team1 && this.team2)
         {
            var headed:Boolean = false;
            for each(var header:DisplayObject in this._factionHeaders)
            {
               headed = headed || header.visible;
            }
            this.team1.visible = this.team2.visible = !this._ranked && !this._squadOnly && !headed;
         }
      }
      
      protected function onListIndexChange(e:Event) : void
      {
         trace("HUD_PL::onListIndexChange::",e.target.name,(e.target as ScrollingList).selectedIndex);
         if((e.target as ScrollingList).selectedIndex == -1)
         {
            return;
         }
         if(e.target == this.team1list)
         {
            this.team2list.selectedIndex = -1;
         }
         else
         {
            this.team1list.selectedIndex = -1;
         }
         this.team2list.validateNow();
         this.team2list.validateNow();
      }
      
      public function set_local_name(value:String) : void
      {
         trace("HUD_PL::set_local_name",value);
         _playerName = value;
         var playerSquad:int = -1;
         var t:uint;
         if(this._players)
         {
            for(t = 0; t < this._players.length; t++)
            {
               if(this._players[t].name == this._playerName)
               {
                  this._players[t].isLocal = true;
                  playerSquad = (this._players[t].squad_id);
               }
            }
            for(t = 0; t < this._players.length; t++)
            {
               if(this._players[t].squad_id == playerSquad)
               {
                  this._players[t].isLocalSquad = true;
               }
            }
            this.splitTeams();
            this.populateTeams();
         }
      }
      
      public function addPlayersList(players:Array) : void
      {
         trace("HUD_PL::addPlayersList!");
         _players = players;
         this.giveHeld(this._players);
         var playerSquad:int = -1;
         for(var t:uint = 0; t < this._players.length; t++)
         {
            trace("_players[t].score",this._players[t].score);
            if(this._players[t].score == undefined)
            {
               this._players[t].score = 0;
            }
            trace("_players[t].score",this._players[t].score,this._players[t].rank);
            if(this._players[t].name == this._playerName)
            {
               this._players[t].isLocal = true;
               playerSquad = (this._players[t].squad_id);
            }
         }
         for(t = 0; t < this._players.length; t++)
         {
            if(this._players[t].squad_id == playerSquad)
            {
               this._players[t].isLocalSquad = true;
            }
         }
         this.splitTeams();
         this.populateTeams();
      }
      
      public function set_online_player(name:String, bool:Boolean) : void
      {
         for(var t:uint = 0; t < this._players.length; t++)
         {
            if(this._players[t].name == name)
            {
               if(this._players[t].online == bool)
               {
                  return;
               }
               break;
            }
         }
         var teamDP:DataProvider = this.columnOf("name",name);
         if(teamDP == null)
         {
            return;
         }
         for(var i:uint = 0; i < teamDP.length; i++)
         {
            if(teamDP[i].name == name)
            {
               teamDP[i].online = bool;
               teamDP.invalidate();
               return;
            }
         }
      }
      
      public function updatePlayer(player:Object) : void
      {
         for(var t:uint = 0; t < this._players.length; t++)
         {
            if(this._players[t].id == player.id)
            {
               origin = this._players[t];
               if(player.kills == origin.kills && player.deaths == origin.deaths && player.ping == origin.ping && player.artifacts == origin.artifacts && player.rank == origin.rank)
               {
                  return;
               }
               break;
            }
         }
         var teamDP:DataProvider = this.columnOf("id",player.id);
         if(teamDP == null)
         {
            return;
         }
         for(var i:uint = 0; i < teamDP.length; i++)
         {
            var origin:Object;
            var j:uint;
            if(teamDP[i].id == player.id)
            {
               if(player.score == undefined)
               {
                  player.score = 0;
               }
               teamDP[i].kills = player.kills;
               teamDP[i].deaths = player.deaths;
               teamDP[i].ping = player.ping;
               teamDP[i].artifacts = player.artifacts;
               teamDP[i].rank = player.rank;
               teamDP[i].score = player.score;
               trace("sortAfterUpdate::");
               if(this._ranked)
               {
                  // new kills may move the player into the other column
                  this.splitTeams();
                  this.populateTeams();
                  return;
               }
               this.sortTeam(teamDP);
               for(j = 0; j < teamDP.length; j++)
               {
                  trace("teamDPS",j,teamDP[i].name,teamDP[j].score,teamDP[j].rank,teamDP[j].kills,teamDP[j].deaths);
               }
               teamDP.invalidate();
               return;
            }
         }
      }
      
      private function sortTeam(team:DataProvider) : void
      {
         for(var i:uint = 0; i < team.length; i++)
         {
            trace("team",i,team[i].name,team[i].score,team[i].rank,team[i].kills,team[i].deaths);
         }
         trace("HUD_PL::sort",team);
         if(this._squadOnly)
         {
            team.sort(this._namesOnly ? PlayerList.playersByClanAndName : PlayerList.playersByScore);
         }
         else if(this._namesOnly)
         {
            team.sort(PlayerList.byClanAndName);
         }
         else if(this._ranked)
         {
            team.sort(PlayerList.byStanding);
         }
         else
         {
            team.sortOn(["score","rank","kills","deaths"],Array.NUMERIC | Array.DESCENDING);
         }
         for(i = 0; i < team.length; i++)
         {
            trace("team",i,team[i].name,team[i].score,team[i].rank,team[i].kills,team[i].deaths);
         }
      }
      
      private static function isAlly(player:Object, index:int, all:Array) : Boolean
      {
         return player.team == TeamSide.ALLY;
      }

      private function splitTeams() : void
      {
         _team1 = new Array();
         _team2 = new Array();
         for(var i:uint = 0; i < this._players.length; i++)
         {
            if(this._players[i].kills == undefined)
            {
               this._players[i].kills = 0;
            }
            if(this._players[i].deaths == undefined)
            {
               this._players[i].deaths = 0;
            }
            if(this._players[i].score == undefined)
            {
               this._players[i].score = 0;
            }
            if(!this._ranked && !this._squadOnly)
            {
               (this._players[i].team == TeamSide.ALLY ? this._team1 : this._team2).push(this._players[i]);
            }
         }
         if(this._squadOnly)
         {
            _team2 = this._players.filter(isAlly);
         }
         if(this._ranked)
         {
            var ranking:Array = this._players.concat();
            ranking.sort(this._namesOnly ? PlayerList.byClanAndName : PlayerList.byStanding);
            _team1 = ranking.slice(0,COLUMN_ROWS);
            _team2 = ranking.slice(COLUMN_ROWS);
         }
      }
      
      private function populateTeams() : void
      {
         _team1DP = new DataProvider(this._team1);
         this.sortTeam(this._team1DP);
         for(i = 0; i < this._team1DP.length; i++)
         {
            trace("teamDP",i,this._team1DP[i].name,this._team1DP[i].score,this._team1DP[i].rank,this._team1DP[i].kills,this._team1DP[i].deaths);
         }
         this.team1list.dataProvider = this._team1DP;
         _team2DP = new DataProvider(this._team2);
         this.sortTeam(this._team2DP);
         this.team2list.dataProvider = this._team2DP;
         if(this._autoSizeLists)
         {
            this.team1list.height = this.team1list.rowHeight * this._team1DP.length;
            this.team2list.height = this.team2list.rowHeight * this._team2DP.length;
         }
         var l:uint = 0;
         var i:uint;
         if(this._team1)
         {
            l = this._team1DP.length;
            for(i = 0; i < l; i++)
            {
               if(this._team1DP[i].name == this._playerName)
               {
                  this.team1list.selectedIndex = i;
                  this.team1list.validateNow();
                  return;
               }
            }
         }
         if(this._team2DP)
         {
            l = this._team2DP.length;
            for(i = 0; i < l; i++)
            {
               if(this._team2DP[i].name == this._playerName)
               {
                  this.team2list.selectedIndex = i;
                  this.team2list.validateNow();
                  return;
               }
            }
         }
      }
   }
}

