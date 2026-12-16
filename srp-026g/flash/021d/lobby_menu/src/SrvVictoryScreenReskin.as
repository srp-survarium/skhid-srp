package
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.controls.VictoryScreen;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;

   // The original results sheet. The controller still owns the ranking,
   // player menus, report history, drop-card actions and reward arithmetic.
   public dynamic class SrvVictoryScreenReskin extends VictoryScreen
   {
      private static const LIGHT:uint = 0xe7e2da;
      private static const SOFT:uint = 0xbec5c3;
      private static const GOLD:uint = 0xffd18a;
      private const coin:HomeSilver = new HomeSilver();

      public function SrvVictoryScreenReskin()
      {
         super();
         var heading:RoomDirectoryPlate = new RoomDirectoryPlate();
         heading.scrollRect = new Rectangle(31,167,755,43);
         heading.mouseEnabled = heading.mouseChildren = false;
         heading.x = 23;
         heading.y = 319;
         heading.scaleX = 1174 / 755;
         addChildAt(heading,getChildIndex(players_list));
         for(var i:int = 0; i < 4; ++i)
         {
            var badge:MovieClip = best_players_container["title" + i];
            badge.icon.visible = false;
            var medal:MovieClip = getChildByName("medal" + i) as MovieClip;
            medal.y = 18;
            badge.addChild(medal);
            style(badge.textFieldTitle,17,GOLD);
            style(badge.textFieldName,16,LIGHT);
            badge.textFieldTitle.y = 4;
            badge.textFieldName.y = 26;
            for each(var suffix:String in ["","2"])
            {
               style(badge["textFieldValueName" + suffix],14,SOFT);
               style(badge["textFieldValue" + suffix],14,LIGHT);
               badge["textFieldValueName" + suffix].y = badge["textFieldValue" + suffix].y = suffix ? 65 : 46;
            }
         }
         style(txAlly,18,LIGHT,122);
         style(txEnemy,18,LIGHT,122);
         btn_close.width = 136;
         buyTreasureMaps.width = 184;
         coin.width = coin.height = 23;
         coin.x = -7;
         coin.y = 6;
         coin.mouseEnabled = coin.mouseChildren = false;
         score_container.score_3.addChildAt(coin,0);
         score_container.score_3.icon.visible = false;
         for each(var slot:MovieClip in [droppedItem,treasureItem])
         {
            var plate:RoomInset = new RoomInset();
            plate.x = -16;
            plate.width = 106;
            plate.height = 78;
            slot.addChildAt(plate,0);
            slot.background.visible = false;
         }
         searchIcon.background.visible = false;
         style(treasureCount,16,GOLD,60,"center");
         style(treasureTextfield,16,LIGHT,228);
         style(dropChanceLabel,17,SOFT,260);
         style(dropChanceValueLabel,20,GOLD,286);
         dropChanceValueLabel.multiline = dropChanceValueLabel.wordWrap = true;
         dropChanceValueLabel.height = 56;
         dropChanceLabel.multiline = dropChanceLabel.wordWrap = true;
         dropChanceLabel.height = 35;
         treasureTextfield.multiline = treasureTextfield.wordWrap = true;
         treasureTextfield.height = 50;
         resetBanner();
      }

      override public function get width() : Number { return 1221; }
      override public function get height() : Number { return 843; }

      private static function style(field:TextField, size:int, colour:uint, span:Number = 0, align:String = "left") : void
      {
         var format:TextFormat = new TextFormat("Calibri",size,colour,true,null,null,null,null,align);
         field.defaultTextFormat = format;
         field.setTextFormat(format);
         field.embedFonts = true;
         field.selectable = field.mouseEnabled = false;
         field.multiline = field.wordWrap = false;
         field.height = size + 8;
         if(span) field.width = span;
      }

      private function resetBanner() : void
      {
         victory_background.gotoAndStop(1);
         ds.gotoAndStop(1);
         ds.visible = false;
         digits(1,"");
         digits(2,"");
      }

      override public function prepare() : void
      {
         super.prepare();
         resetBanner();
         buyTreasureMaps.label = LocalizationData.getName("buy_treasure_maps");
      }

      override public function setData(value:Object) : void
      {
         // A report reopened after a longer one must not count its rows.
         for(var i:int = 0; i < 3; ++i)
         {
            var row:MovieClip = totalScore.section_1["score" + i];
            row.money_value = row.exp_value = row.rep_value = 0;
            row.visible = false;
         }
         super.setData(value);
         if(!parent) return;
         var result:int = Math.max(0,Math.min(5,int(value.match_result)));
         victory_background.gotoAndStop(_victory ? 1 : 2);
         ds.visible = true;
         ds.gotoAndStop(result + 1);
         ds.textField.text = victoryPlate.textField.text;
         var scored:Boolean = victoryPlate.textScore.text.length > 0;
         digits(1,scored ? String(value.team1_score) : "");
         digits(2,scored ? String(value.team2_score) : "");
         // The last-survivor indicators still belong to the result. The
         // old title and score are already on the original banner.
         for(i = 0; i < victoryPlate.numChildren; ++i)
         {
            var part:DisplayObject = victoryPlate.getChildAt(i);
            if(part != victoryPlate.team1LastPlayers && part != victoryPlate.team2LastPlayers)
               part.visible = false;
         }
         var count:int = 0;
         for(i = 0; i < 4; ++i)
         {
            var badge:MovieClip = best_players_container["title" + i];
            if(!badge.visible) continue;
            MovieClip(badge.getChildByName("medal" + i)).gotoAndStop(i + 1);
            badge.x = count++ * 278;
         }
         best_players_container.x = Math.round((width - count * 278) / 2 + 11);
         showStash();
      }

      // Each reel has 0..10 for each side, first steel, then gold.
      // Later matches can finish above ten. Use individual digits then.
      private function digits(side:int, score:String) : void
      {
         var single:Boolean = score == "10";
         var count:int = single ? 1 : score.length;
         // Wider numbers grow away from the wings of the victory medal.
         var shift:int = Math.max(0,count - 2) * 16;
         var middle:int = side == 1 ? 390 - shift : 816 + shift;
         var offset:int = (side - 1) * 11 + (_victory ? 22 : 0);
         for(var i:int = 0; i < 5; ++i)
         {
            var reel:MovieClip = i == 0 ? (side == 1 ? team1_ponts : team2_ponts)
               : getChildByName("points" + side + "_" + i) as MovieClip;
            reel.visible = i < count;
            reel.gotoAndStop(i < count ? 1 + offset + (single ? 10 : int(score.charAt(i))) : 1);
            reel.x = Math.round(middle + 32 * (i - (count - 1) / 2) - reel.width / 2);
         }
      }

      override public function updateScores() : void
      {
         super.updateScores();
         if(!_data) return;
         var strip:Array = [score_container.score_0,score_container.score_3];
         if(score_container.score_1.visible) strip.push(score_container.score_1);
         var pos:int = Math.round(width / 2 - strip.length * 82);
         for each(var item:MovieClip in strip)
         {
            style(item.textField,22,LIGHT,115);
            item.x = pos + 82 - Math.round((item.textField.textWidth + 14) / 2);
            item.y = 0;
            pos += 164;
         }
         ledger();
      }

      override protected function calculateSpendMoney() : void
      {
         super.calculateSpendMoney();
         if(_data) ledger();
      }

      override public function setSpendMoney(autobuy:int) : void
      {
         super.setSpendMoney(autobuy);
         if(_data) ledger();
      }

      private static function amounts(row:MovieClip, primary:Boolean = false) : void
      {
         var i:int = 0;
         for each(var key:String in ["money","exp","rep"])
         {
            var field:TextField = row[key];
            field.x = 248 + i++ * 97;
            style(field,primary ? 18 : 15,primary ? GOLD : LIGHT,97,"center");
         }
         style(row.label,primary ? 18 : 15,primary ? GOLD : SOFT,188);
         style(row.value,15,LIGHT,52,"right");
         row.value.x = 186;
      }

      private function ledger() : void
      {
         var columns:MovieClip = totalScore.columns;
         columns.x = 260;
         var i:int = 0;
         for each(var title:TextField in [columns.textFieldMoney,columns.textFieldExp,columns.textFieldRep])
         {
            title.x = 97 * i++;
            style(title,16,LIGHT,97,"center");
         }
         var entries:MovieClip = totalScore.section_1;
         entries.y = 42;
         var top:int = 0;
         for(i = 0; i < 3; ++i)
         {
            var row:MovieClip = entries["score" + i];
            if(!row.visible) continue;
            // A private room can return three all-zero components. Keep
            // real counts even when the match awarded no experience.
            row.visible = int(row.value.text) != 0 || row.money_value != 0 || row.exp_value != 0 || row.rep_value != 0;
            if(!row.visible) continue;
            amounts(row);
            row.y = top;
            top += 30;
         }
         var bonus:MovieClip = totalScore.section_2;
         bonus.y = entries.y + top + 8;
         top = 0;
         for each(row in [bonus.scoreQuests,bonus.scoreEquipment,bonus.scoreDaily])
         {
            row.visible = int(parseInt(row.money.text)) != 0 || int(parseInt(row.exp.text)) != 0 || int(parseInt(row.rep.text)) != 0;
            if(!row.visible) continue;
            row.y = top;
            amounts(row);
            top += 30;
         }
         // The outgoing costs are already included in the net total. Keep
         // each charged line and its hover details, never a row for zero.
         var sums:MovieClip = totalScore.section_3;
         sums.y = bonus.y + top;
         sums.scoreWasted.visible = false;
         top = 0;
         for each(row in [sums.wastedAmmo,sums.wastedItems])
         {
            row.visible = int(row.value.text) != 0;
            if(!row.visible) continue;
            row.y = top;
            row.value.x = 260;
            style(row.value,15,LIGHT,97,"center");
            style(row.label,15,SOFT,240);
            top += 30;
         }
         sums.scoreTotal.y = top + 10;
         amounts(sums.scoreTotal,true);
      }

      override public function setMatchItemsDrop(value:Object) : void
      {
         super.setMatchItemsDrop(value);
         // A guaranteed drop is identified by its name. An older report
         // with a real roll also keeps its probability and breakdown.
         droppedItem.visible = Boolean(value);
         noDroppedItemDescr.visible = false;
         var chance:Boolean = _data && _data.dropChance > 0 && _data.dropChance < 1;
         dropChanceValueLabel.visible = dropChanceLabel.visible = Boolean(value) || chance;
         dropChanceValueLabel.x = dropChanceLabel.x = value ? 210 : 66;
         dropChanceValueLabel.width = 286;
         hintChanceArea.x = dropChanceLabel.x;
         hintChanceArea.visible = chance;
         var percent:String = dropChanceValueLabel.text + "%";
         dropChanceLabel.text = value ? LocalizationData.getName("reward") + (chance ? "   " + percent : "")
            : LocalizationData.getName("item_drop_chance_label");
         dropChanceValueLabel.text = value ? value.name : percent;
      }

      override protected function openCard() : void
      {
         super.openCard();
         showStash();
      }

      override protected function greyCard() : void
      {
         super.greyCard();
         showStash();
      }

      override protected function showDropItem(value:ItemData) : void
      {
         super.showDropItem(value);
         showStash();
      }

      private function showStash() : void
      {
         var item:Object = treasureItem.itemSlot.data;
         var available:Boolean = !_cardsDone[_match_id] && !item;
         treasureItem.visible = treasureTextfield.visible = Boolean(item) || available;
         buyTreasureMaps.visible = treasureCount.visible = spriteTreasure.visible = available;
         treasureTextfield.text = item ? item.name : LocalizationData.getName("treasure_map_advert");
      }
   }
}
