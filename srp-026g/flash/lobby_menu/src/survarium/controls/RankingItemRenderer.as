package survarium.controls
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.controls.ListItemRenderer;
   import survarium.constants.Colors;

   // A row of the Players page, and the player's own place over the list (`playerPlace`): its place,
   // name and favourite weapon (FavouriteWeapon), the weapon's icon and the matches played with it, in
   // the column the stock rating had. No rating, no change of one.
   public class RankingItemRenderer extends ListItemRenderer
   {

      // The icon's most: a row's height (23) less a pixel above and below, and as wide as a long gun is at it.
      private static const ICON_HEIGHT:Number = 21;

      private static const ICON_WIDTH:Number = 72;

      // Between the icon and the number.
      private static const GAP:Number = 6;

      public var moveSing:MovieClip;

      public var txPlace:TextField;

      public var txNickname:TextField;

      public var txRanking:TextField;

      public var txRankingMoved:TextField;

      public var background:MovieClip;

      // The favourite's icon, left of the number; hidden without one.
      public var weaponIcon:Bitmap = new Bitmap();

      // The favourite's items_dict id; 0 without one.
      public var weaponDictId:int;

      // The own place's room in its box (PlayerRanking.placeOwn): from after its label to where its number
      // ends; NaN for a row, whose icon starts where the stock number did (_columnX).
      private var _ownLeft:Number = NaN;

      private var _ownRight:Number = NaN;

      private var _columnX:Number;

      public function RankingItemRenderer()
      {
         super();
         this.moveSing.visible = false;
         this.txRankingMoved.text = "";
         this.txRankingMoved.visible = false;
         this._columnX = this.txRanking.x;
         addChild(this.weaponIcon);
      }

      // The own place's room: its number ends at `right`, its icon begins at `left` or after it (smaller
      // where a long label and a long number leave less than its size).
      public function placeOwn(left:Number, right:Number) : void
      {
         this._ownLeft = left;
         this._ownRight = right;
         this.showFavourite();
      }

      override public function get data() : Object
      {
         return _data;
      }

      override public function set data(value:Object) : void
      {
         if(_data == value)
         {
            return;
         }
         if(name == "playerPlace")
         {
            this.background.visible = false;
         }
         if(this.background)
         {
            this.background.gotoAndStop(index % 2 == 0 ? 1 : 2);
         }
         _data = value;
         if(_data)
         {
            this.txPlace.text = _data.place;
            this.txNickname.text = _data.nickname;
            if(name != "playerPlace")
            {
               if(_data.is_local)
               {
                  this.txNickname.textColor = Colors.PLAYER;
                  this.txPlace.textColor = Colors.PLAYER;
                  this.txRanking.textColor = Colors.PLAYER;
               }
               else if(this.txNickname.textColor != 13354941)
               {
                  this.txNickname.textColor = 13354941;
                  this.txPlace.textColor = 13354941;
                  this.txRanking.textColor = 13354941;
               }
            }
         }
         else
         {
            this.txPlace.text = "";
            this.txNickname.text = "";
         }
         this.showFavourite();
      }

      // The favourite's icon and number, or nothing.
      public function showFavourite() : void
      {
         var games:int = FavouriteWeapon.games(_data);
         this.weaponDictId = FavouriteWeapon.weapon(_data);
         var icon:BitmapData = games > 0 ? FavouriteWeapon.icon(this.weaponDictId) : null;
         this.txRanking.text = games > 0 ? String(games) : "";
         this.weaponIcon.bitmapData = icon;
         this.weaponIcon.visible = icon != null;
         var width:Number = icon != null ? Math.round(Math.min(ICON_WIDTH,icon.width * ICON_HEIGHT / icon.height)) : 0;
         // Where the number's text begins (the field may align it anywhere in itself: its line's x).
         var text:Number;
         if(isNaN(this._ownRight))
         {
            this.weaponIcon.x = this._columnX + 2;
            text = this._columnX + 2 + (icon != null ? width + GAP : 0);
         }
         else
         {
            text = Math.round(this._ownRight - this.txRanking.textWidth);
            width = Math.max(1,Math.min(width,text - GAP - this._ownLeft));
            this.weaponIcon.x = text - GAP - width;
         }
         this.txRanking.x = text - this.txRanking.getLineMetrics(0).x;
         if(icon == null)
         {
            return;
         }
         var height:Number = Math.round(width * icon.height / icon.width);
         this.weaponIcon.smoothing = true;
         this.weaponIcon.width = width;
         this.weaponIcon.height = height;
         this.weaponIcon.y = Math.round(this.txRanking.y + (this.txRanking.height - height) / 2);
      }

      override protected function configUI() : void
      {
         super.configUI();
         this.moveSing.gotoAndStop("empty");
         preventAutosizing = true;
      }
   }
}
