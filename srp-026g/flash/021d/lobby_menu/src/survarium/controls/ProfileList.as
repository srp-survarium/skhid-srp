package survarium.controls
{
   import flash.display.MovieClip;
   import scaleform.clik.controls.TileList;
   
   public class ProfileList extends TileList
   {
      
      public var _body:MovieClip;
      
      protected var _fncCallBack:Function;
      
      protected var _maxCols:int = 10;
      
      public function ProfileList()
      {
         super();
      }
      
      public function registerCallBack(param1:Function) : *
      {
         this._fncCallBack = param1;
      }
      
      public function moveLeft() : *
      {
         scrollPosition = scrollPosition - 1;
      }
      
      public function moveRith() : *
      {
         scrollPosition += 1;
      }
      
      override protected function draw() : void
      {
         this._maxCols = int(width / columnWidth);
         if(_dataProvider.length > this._maxCols)
         {
            width = columnWidth * (this._maxCols - 1);
            if(this._fncCallBack is Function)
            {
               this._fncCallBack(true);
            }
         }
         else
         {
            width = columnWidth * this._maxCols;
            if(this._fncCallBack is Function)
            {
               this._fncCallBack(false);
            }
         }
         super.draw();
      }
   }
}

